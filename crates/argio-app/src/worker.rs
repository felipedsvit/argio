//! Thread de entrada e saída: um disco lento não pode congelar a janela (ADR-008).

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::Instant;

/// Função que avisa a interface de que há um resultado para buscar. É chamada fora da thread dela.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

type Job<D, T> = Box<dyn FnOnce(&D) -> T + Send>;

/// A thread terminou sem responder, e os pedidos pendentes se perderam.
pub(crate) struct Lost;

/// Fila de trabalhos, executados um de cada vez e na ordem dos pedidos.
pub(crate) struct Worker<D, T> {
    disk: Arc<D>,
    notify: Notify,
    running: Option<Running<D, T>>,
    pending: usize,
}

struct Running<D, T> {
    jobs: Sender<Job<D, T>>,
    results: Receiver<T>,
}

impl<D: Send + Sync + 'static, T: Send + 'static> Worker<D, T> {
    pub(crate) fn new(disk: D, notify: Notify) -> Self {
        Self { disk: Arc::new(disk), notify, running: None, pending: 0 }
    }

    /// Uma fila independente com o mesmo disco e notificação.
    pub(crate) fn sibling(&self) -> Self {
        Self {
            disk: Arc::clone(&self.disk),
            notify: Arc::clone(&self.notify),
            running: None,
            pending: 0,
        }
    }

    /// `name` identifica o trabalho no registro local, com a duração dele.
    pub(crate) fn send(&mut self, name: &'static str, job: impl FnOnce(&D) -> T + Send + 'static) {
        let job = move |disk: &D| {
            let start = Instant::now();
            let result = job(disk);
            tracing::info!(operation = name, ms = start.elapsed().as_millis());
            result
        };
        let running = self
            .running
            .get_or_insert_with(|| start(Arc::clone(&self.disk), Arc::clone(&self.notify)));
        // Se a thread já terminou, `receive` informa a perda deste pedido e dos anteriores.
        drop(running.jobs.send(Box::new(job)));
        self.pending += 1;
    }

    /// O próximo resultado, se houver. Depois de uma perda, o próximo pedido inicia outra thread.
    pub(crate) fn receive(&mut self) -> Option<Result<T, Lost>> {
        match self.running.as_ref()?.results.try_recv() {
            Ok(result) => {
                self.pending -= 1;
                Some(Ok(result))
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.running = None;
                self.pending = 0;
                Some(Err(Lost))
            }
        }
    }

    /// Se não há pedido sem resposta.
    pub(crate) fn is_idle(&self) -> bool {
        self.pending == 0
    }
}

/// Avisa também quando a thread termina, inclusive por pânico, depois de fechar o canal.
struct Outbox<T> {
    results: Option<Sender<T>>,
    notify: Notify,
}

impl<T> Drop for Outbox<T> {
    fn drop(&mut self) {
        drop(self.results.take());
        (self.notify)();
    }
}

fn start<D: Send + Sync + 'static, T: Send + 'static>(
    disk: Arc<D>,
    notify: Notify,
) -> Running<D, T> {
    let (jobs, queue) = channel::<Job<D, T>>();
    let (sender, results) = channel();
    let outbox = Outbox { results: Some(sender), notify };
    let run = move || {
        let Outbox { results, notify } = &outbox;
        for job in queue {
            let result = job(&disk);
            if results.as_ref().is_none_or(|results| results.send(result).is_err()) {
                return;
            }
            notify();
        }
    };
    // Se o sistema recusar a thread, `outbox` é descartado e a perda é informada do mesmo jeito.
    drop(thread::Builder::new().name("argio-io".to_owned()).spawn(run));
    Running { jobs, results }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Se o aviso viesse antes, a interface não acharia nada e não seria avisada de novo.
    #[test]
    fn end_of_the_thread_should_be_visible_when_the_notice_arrives() {
        let (sender, results) = channel::<()>();
        let (results, seen) = (Mutex::new(results), Arc::new(Mutex::new(None)));
        let slot = Arc::clone(&seen);
        let notify: Notify = Arc::new(move || {
            *slot.lock().unwrap() = Some(results.lock().unwrap().try_recv());
        });
        drop(Outbox { results: Some(sender), notify });
        assert_eq!(*seen.lock().unwrap(), Some(Err(TryRecvError::Disconnected)));
    }
}
