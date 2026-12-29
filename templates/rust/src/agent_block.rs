use std::future::{ready, Future};

use crate::primitives::{Block, Outcome, OutputPort, Runtime};

#[derive(Debug)]
pub struct AgentCompletion<I, O>
{
    pub agent_id: String,
    pub input: I,
    pub result: Outcome<O>,
}

pub type AgentBlock<C, I, O> = Block<C, I, OutputPort<C, AgentCompletion<I, O>>>;

pub fn agent_block<C: 'static, I: 'static, O: 'static>(
    rt: &mut Runtime<C>,
    agent_id: impl Into<String>,
    behavior: impl Fn(&mut C, &I) -> Outcome<O> + 'static,
) -> AgentBlock<C, I, O>
{
    agent_block_async(rt, agent_id, move |state, input| ready(behavior(state, input)))
}

pub fn agent_block_async<C: 'static, I: 'static, O: 'static, F>(
    rt: &mut Runtime<C>,
    agent_id: impl Into<String>,
    behavior: impl Fn(&mut C, &I) -> F + 'static,
) -> AgentBlock<C, I, O>
where
    F: Future<Output = Outcome<O>> + 'static,
{
    let id = agent_id.into();
    let port = OutputPort::<C, AgentCompletion<I, O>>::default();
    rt.block(port, move |ctx, input: I, completed| {
        let agent_id = id.clone();
        let output = completed.clone();
        let future = behavior(&mut ctx.state, &input);
        ctx.defer(future, move |ctx, result| {
            output.send(ctx, AgentCompletion { agent_id, input, result })
        });
        Ok(())
    })
}

pub struct AgentInvocation<I>
{
    pub input: I,
    pub can_start: Box<dyn Fn() -> bool>,
}

impl<I> AgentInvocation<I>
{
    pub fn new(input: I, can_start: impl Fn() -> bool + 'static) -> Self
    {
        Self { input, can_start: Box::new(can_start) }
    }
}

pub fn create_agent_executor<C: 'static, I: 'static, O: 'static>(
    rt: &mut Runtime<C>,
    agent_id: impl Into<String>,
    behavior: impl Fn(&mut C, &I) -> Outcome<O> + 'static,
) -> AgentBlock<C, AgentInvocation<I>, O>
{
    create_agent_executor_async(rt, agent_id, move |state, input| ready(behavior(state, input)))
}

pub fn create_agent_executor_async<C: 'static, I: 'static, O: 'static, F>(
    rt: &mut Runtime<C>,
    agent_id: impl Into<String>,
    behavior: impl Fn(&mut C, &I) -> F + 'static,
) -> AgentBlock<C, AgentInvocation<I>, O>
where
    F: Future<Output = Outcome<O>> + 'static,
{
    agent_block_async(rt, agent_id, move |state, invocation: &AgentInvocation<I>| {
        let pending = if (invocation.can_start)()
        {
            Some(behavior(state, &invocation.input))
        }
        else
        {
            None
        };
        async move {
            match pending
            {
                Some(future) => future.await,
                None => Err("Invocation expired before execution".into()),
            }
        }
    })
}
