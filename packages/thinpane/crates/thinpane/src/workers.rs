use std::{
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

type Job = Box<dyn FnOnce() + Send>;

/// Threads for work that takes long. They start with the first job, and end once
/// this is gone.
pub struct Workers {
    name: &'static str,
    count: usize,
    queue: OnceLock<Sender<Job>>,
}

impl Workers {
    pub fn new(name: &'static str, count: usize) -> Self {
        Self {
            name,
            count,
            queue: OnceLock::new(),
        }
    }

    /// Runs a job after those that came before it.
    pub fn run(&self, job: impl FnOnce() + Send + 'static) {
        let queue = self.queue.get_or_init(|| start(self.name, self.count));
        queue
            .send(Box::new(job))
            .expect("the threads run as long as there's a queue");
    }
}

fn start(name: &str, count: usize) -> Sender<Job> {
    let (queue, waiting) = channel();
    let waiting = Arc::new(Mutex::new(waiting));
    for _ in 0..count {
        let waiting = waiting.clone();
        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || work(&waiting))
            .expect("failed to start a thread");
    }
    queue
}

fn work(waiting: &Mutex<Receiver<Job>>) {
    loop {
        // Another thread can take the next job while this one runs.
        let job = waiting.lock().unwrap().recv();
        let Ok(job) = job else {
            return;
        };
        job();
    }
}
