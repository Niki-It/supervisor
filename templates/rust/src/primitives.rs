use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::sync::{mpsc, Arc};
use std::task::{Context, Poll, Wake, Waker};

pub type Outcome<T = ()> = Result<T, String>;
type Job<C> = Box<dyn FnOnce(&mut Runtime<C>) -> Outcome>;
type Handler<C, T> = dyn Fn(&mut Runtime<C>, T) -> Outcome;
type Task<C> = Pin<Box<dyn Future<Output = Job<C>>>>;

pub struct InputPort<C, T>
{
    owner: Weak<()>,
    handler: Weak<Handler<C, T>>,
}

impl<C, T> Clone for InputPort<C, T>
{
    fn clone(&self) -> Self
    {
        Self { owner: self.owner.clone(), handler: self.handler.clone() }
    }
}

pub struct OutputPort<C, T>(Rc<RefCell<Option<InputPort<C, T>>>>);

impl<C, T> Clone for OutputPort<C, T>
{
    fn clone(&self) -> Self
    {
        Self(self.0.clone())
    }
}

impl<C, T> Default for OutputPort<C, T>
{
    fn default() -> Self
    {
        Self(Rc::new(RefCell::new(None)))
    }
}

impl<C: 'static, T: 'static> OutputPort<C, T>
{
    pub fn send(&self, ctx: &mut Runtime<C>, value: T) -> Outcome
    {
        if let Some(target) = self.0.borrow().as_ref()
        {
            ctx.dispatch(target, value)?;
        }
        Ok(())
    }
}

pub fn link<C, T>(source: &OutputPort<C, T>, target: &InputPort<C, T>) -> Outcome
{
    let mut slot = source.0.borrow_mut();
    if slot.is_some()
    {
        return Err("Output already linked".into());
    }
    *slot = Some(target.clone());
    Ok(())
}

pub fn unlink<C, T>(source: &OutputPort<C, T>)
{
    *source.0.borrow_mut() = None;
}

pub struct Block<C, I, P>
{
    pub input: InputPort<C, I>,
    pub outputs: P,
}

pub struct Composition<I, O>
{
    pub inputs: I,
    pub outputs: O,
}

// Only the wake notification can cross threads. The graph stays local.
struct Notify
{
    id: usize,
    sender: mpsc::Sender<usize>,
}

impl Wake for Notify
{
    fn wake(self: Arc<Self>)
    {
        let _ = self.sender.send(self.id);
    }
}

pub struct Runtime<C>
{
    pub state: C,
    owner: Rc<()>,
    // Ports refer weakly to handlers so cyclic graphs can be dropped.
    handlers: Vec<Box<dyn Any>>,
    queue: VecDeque<Job<C>>,
    tasks: HashMap<usize, Task<C>>,
    next_id: usize,
    sender: mpsc::Sender<usize>,
    ready: mpsc::Receiver<usize>,
}

impl<C: 'static> Runtime<C>
{
    pub fn new(state: C) -> Self
    {
        let (sender, ready) = mpsc::channel();
        Self {
            state,
            owner: Rc::new(()),
            handlers: Vec::new(),
            queue: VecDeque::new(),
            tasks: HashMap::new(),
            next_id: 0,
            sender,
            ready,
        }
    }

    pub fn block<I: 'static, P: Clone + 'static>(
        &mut self,
        outputs: P,
        handle: impl Fn(&mut Self, I, &P) -> Outcome + 'static,
    ) -> Block<C, I, P>
    {
        let ports = outputs.clone();
        let handler: Rc<Handler<C, I>> = Rc::new(move |ctx, value| handle(ctx, value, &ports));
        let input = InputPort {
            owner: Rc::downgrade(&self.owner),
            handler: Rc::downgrade(&handler),
        };
        self.handlers.push(Box::new(handler));
        Block { input, outputs }
    }

    pub fn dispatch<T: 'static>(&mut self, port: &InputPort<C, T>, value: T) -> Outcome
    {
        if !port.owner.ptr_eq(&Rc::downgrade(&self.owner))
        {
            return Err("Input belongs to another runtime".into());
        }
        let handle = port.handler.upgrade().ok_or("Input expired")?;
        self.queue.push_back(Box::new(move |ctx| handle(ctx, value)));
        Ok(())
    }

    // A future owns its input. Only its continuation borrows the runtime.
    pub fn defer<F, T>(
        &mut self,
        future: F,
        finish: impl FnOnce(&mut Self, T) -> Outcome + 'static,
    )
    where
        F: Future<Output = T> + 'static,
        T: 'static,
    {
        let id = self.next_id;
        self.next_id += 1;
        self.tasks.insert(id, Box::pin(async move {
            let value = future.await;
            let job: Job<C> = Box::new(move |ctx| finish(ctx, value));
            job
        }));
        self.poll_task(id);
    }

    fn poll_task(&mut self, id: usize)
    {
        let Some(task) = self.tasks.get_mut(&id) else { return };
        let waker = Waker::from(Arc::new(Notify { id, sender: self.sender.clone() }));
        if let Poll::Ready(job) = task.as_mut().poll(&mut Context::from_waker(&waker))
        {
            self.tasks.remove(&id);
            self.queue.push_back(job);
        }
    }

    pub fn run(&mut self) -> Outcome
    {
        let mut errors = Vec::new();
        while !self.queue.is_empty() || !self.tasks.is_empty()
        {
            if let Some(job) = self.queue.pop_front()
            {
                if let Err(error) = job(self)
                {
                    errors.push(error);
                }
            }
            if !self.tasks.is_empty()
            {
                if let Ok(id) = self.ready.try_recv()
                {
                    self.poll_task(id);
                }
                else if self.queue.is_empty()
                {
                    let id = self.ready.recv().map_err(|e| e.to_string())?;
                    self.poll_task(id);
                }
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
    }
}

pub type NodeBlock<C, T> = Block<C, T, OutputPort<C, T>>;
pub type Trigger<C, T> = NodeBlock<C, T>;
pub type MapBlock<C, I, O> = Block<C, I, OutputPort<C, O>>;
pub type SinkBlock<C, T> = Block<C, T, ()>;
pub type IfBlock<C, T> = Block<C, T, (OutputPort<C, T>, OutputPort<C, T>)>;
pub type Router<C, T> = Block<C, T, BTreeMap<String, OutputPort<C, T>>>;
pub type Broadcast<C, T> = Router<C, Rc<T>>;

pub fn node<C: 'static, T: 'static>(rt: &mut Runtime<C>) -> NodeBlock<C, T>
{
    rt.block(OutputPort::default(), |ctx, value, out| out.send(ctx, value))
}

pub use self::node as trigger;

pub fn map<C: 'static, I: 'static, O: 'static>(
    rt: &mut Runtime<C>,
    transform: impl Fn(&mut C, I) -> O + 'static,
) -> MapBlock<C, I, O>
{
    rt.block(OutputPort::default(), move |ctx, input, out| {
        let value = transform(&mut ctx.state, input);
        out.send(ctx, value)
    })
}

pub fn sink<C: 'static, T: 'static>(
    rt: &mut Runtime<C>,
    consume: impl Fn(&mut C, T) + 'static,
) -> SinkBlock<C, T>
{
    rt.block((), move |ctx, input, _| {
        consume(&mut ctx.state, input);
        Ok(())
    })
}

pub fn if_block<C: 'static, T: 'static>(
    rt: &mut Runtime<C>,
    test: impl Fn(&mut C, &T) -> bool + 'static,
) -> IfBlock<C, T>
{
    let ports = (OutputPort::default(), OutputPort::default());
    rt.block(ports, move |ctx, input, (yes, no)| {
        let out = if test(&mut ctx.state, &input) { yes } else { no };
        out.send(ctx, input)
    })
}

fn named<C, T>(names: &[&str]) -> Outcome<BTreeMap<String, OutputPort<C, T>>>
{
    let mut ports = BTreeMap::new();
    for name in names
    {
        if ports.insert(name.to_string(), OutputPort::default()).is_some()
        {
            return Err(format!("Duplicate output: {name}"));
        }
    }
    Ok(ports)
}

pub fn router<C: 'static, T: 'static>(
    rt: &mut Runtime<C>,
    names: &[&str],
    select: impl Fn(&mut C, &T) -> String + 'static,
) -> Outcome<Router<C, T>>
{
    Ok(rt.block(named::<C, T>(names)?, move |ctx, input, outputs| {
        let name = select(&mut ctx.state, &input);
        let out = outputs.get(&name).ok_or_else(|| format!("Unknown route: {name}"))?;
        out.send(ctx, input)
    }))
}

pub fn broadcast<C: 'static, T: 'static>(
    rt: &mut Runtime<C>,
    names: &[&str],
) -> Outcome<Broadcast<C, T>>
{
    let ports = named::<C, Rc<T>>(names)?;
    let order: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    Ok(rt.block(ports, move |ctx, input: Rc<T>, outputs| {
        for name in &order
        {
            outputs[name].send(ctx, Rc::clone(&input))?;
        }
        Ok(())
    }))
}
