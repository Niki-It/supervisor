// Edit this file only. See HELP.md for the graph and agent APIs.
use crate::agent_block::{agent_block, AgentCompletion};
use crate::primitives::{link, sink, trigger, Outcome, Runtime};

#[derive(Default)]
struct State
{
    answer: Option<Outcome<String>>,
}

pub fn run() -> Outcome
{
    let mut rt = Runtime::new(State::default());
    let start = trigger::<_, String>(&mut rt);

    // Local example. No model or Core connection is required.
    let worker = agent_block(&mut rt, "normalize", |_, input: &String| {
        let text = input.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty()
        {
            return Err("Empty input".into());
        }
        Ok(text)
    });

    let finish = sink(&mut rt, |state, done: AgentCompletion<String, String>| {
        state.answer = Some(done.result);
    });

    link(&start.outputs, &worker.input)?;
    link(&worker.outputs, &finish.input)?;

    let input = std::env::args().nth(1).unwrap_or_else(|| "Hello,   workflow!".into());
    rt.dispatch(&start.input, input)?;
    rt.run()?;

    let answer = rt.state.answer.ok_or("No completion received")??;
    println!("{answer}");
    Ok(())
}
