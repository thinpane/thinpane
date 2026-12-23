use std::{
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

/// Decoding takes a lot of memory, so only this many images are read at once.
const COUNT: usize = 2;

type Job = Box<dyn FnOnce() + Send>;

/// Threads that read images. They start with the first job, and end once this is
/// gone.
#[derive(Default)]
pub struct Workers {
    queue: OnceLock<Sender<Job>>,
}

impl Workers {
    /// Runs a job after those that came before it.
    pub fn run(&self, job: impl FnOnce() + Send + 'static) {
        let queue = self.queue.get_or_init(start);
        queue
            .send(Box::new(job))
            .expect("the threads run as long as there's a queue");
    }
}

fn start() -> Sender<Job> {
    let (queue, waiting) = channel();
    let waiting = Arc::new(Mutex::new(waiting));
    for _ in 0..COUNT {
        let waiting = waiting.clone();
        thread::Builder::new()
            .name("images".to_owned())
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
