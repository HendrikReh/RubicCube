//! Keeps the cubes on the disk without holding up a frame.
//!
//! One worker at a time has the [Store], so orders are carried out one after
//! the other. While it is busy, only the newest revision of a cube waits.
//! What could not be done stays here and is tried again with the next order.

use super::Workspace;
use crate::physical::store::{Entry, State, Status, Store};
use crate::physical::{Error, Group, Id, Profile, Session};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use std::path::PathBuf;

/// What the workspace wants done on the disk.
#[derive(Clone, Debug)]
pub enum Order {
    /// A new cube or the next revision of one.
    Keep(Box<Session>),
    Load(Id),
    Delete(Id),
    SaveProfile(Profile),
    DeleteProfile(Id),
    /// Forget the confirmed turns, at that time.
    Shorten(Id, u64),
    Retry,
}

impl Order {
    /// Nobody wants the old one any more.
    fn replaces(&self, old: &Order) -> bool {
        match (self, old) {
            (Order::Keep(new), Order::Keep(old)) => new.id() == old.id(),
            (Order::Delete(id), Order::Keep(old)) => *id == old.id(),
            (Order::SaveProfile(new), Order::SaveProfile(old)) => new.id == old.id,
            (Order::DeleteProfile(id), Order::SaveProfile(old)) => *id == old.id,
            _ => false,
        }
    }
}

/// How things are after some orders.
pub struct Report {
    pub status: Status,
    /// Quitting now would lose something.
    pub unsaved: bool,
    pub entries: Vec<Entry>,
    /// Only once, after opening.
    pub opened: Option<(State, Vec<Profile>)>,
    pub loaded: Vec<(Id, Result<Session, Error>)>,
}

struct Done {
    store: Box<Store>,
    report: Report,
    /// Orders that did not get as far as the store.
    left: Vec<Order>,
}

/// Without a folder, cubes only live in the workspace.
#[derive(Resource, Default)]
pub struct Shelf {
    folder: Option<PathBuf>,
    store: Option<Box<Store>>,
    waiting: Vec<Order>,
    left: Vec<Order>,
    job: Option<Task<Done>>,
}

impl Shelf {
    /// The cubes in `folder`/physical. Nothing is read before the first frame.
    pub fn at(folder: Option<PathBuf>) -> Self {
        let mut shelf = Self::default();
        shelf.folder = folder;
        shelf
    }

    fn exists(&self) -> bool {
        self.folder.is_some() || self.store.is_some() || self.job.is_some()
    }

    pub fn is_busy(&self) -> bool {
        self.job.is_some()
    }

    fn take(&mut self, order: Order) {
        self.left.retain(|old| !order.replaces(old));
        let place = self.waiting.iter().position(|old| order.replaces(old));
        match place {
            // In its old place, so that a later order still comes later.
            Some(place) if matches!(order, Order::Keep(_) | Order::SaveProfile(_)) => {
                self.waiting[place] = order;
            }
            _ => {
                self.waiting.retain(|old| !order.replaces(old));
                self.waiting.push(order);
            }
        }
    }

    fn start(&mut self) {
        if self.job.is_some() {
            return;
        }
        let folder = self.folder.take();
        if folder.is_none() && self.waiting.is_empty() {
            return;
        }
        let store = self.store.take();
        let mut orders = std::mem::take(&mut self.left);
        orders.append(&mut self.waiting);
        let work = async move { work(folder, store, orders) };
        let pool = AsyncComputeTaskPool::get();
        #[cfg(not(test))]
        let task = pool.spawn(work);
        // Headless tests tick this executor to control when results arrive.
        #[cfg(test)]
        let task = pool.spawn_local(work);
        self.job = Some(task);
    }

    fn collect(&mut self, done: Done) -> Report {
        let Done { store, report, left } = done;
        self.store = Some(store);
        self.left = left;
        self.job = None;
        report
    }

    /// Everything that is still under way or waiting, in this thread.
    fn finish(&mut self) {
        if let Some(job) = self.job.take() {
            #[cfg(test)]
            AsyncComputeTaskPool::get().with_local_executor(|executor| {
                while !job.is_finished() {
                    executor.try_tick();
                }
            });
            let done = block_on(job);
            self.collect(done);
        }
        let mut orders = std::mem::take(&mut self.left);
        orders.append(&mut self.waiting);
        if let Some(store) = &mut self.store
            && (!orders.is_empty() || store.unsaved())
        {
            orders.push(Order::Retry);
            carry_out(store, orders);
        }
    }
}

/// Quitting drops the shelf, with Cmd-Q as well. The last turn has been
/// confirmed by then, so it has to get to the disk.
impl Drop for Shelf {
    fn drop(&mut self) {
        self.finish();
    }
}

fn work(folder: Option<PathBuf>, store: Option<Box<Store>>, orders: Vec<Order>) -> Done {
    let mut opened = None;
    let mut loaded = Vec::new();
    let mut store = store.unwrap_or_else(|| {
        let folder = folder.expect("a shelf has a folder or a store");
        let mut store = Box::new(Store::open(&folder));
        // Few enough to have at hand. Solved ones wait until someone asks.
        for entry in store.entries().into_iter().rev() {
            let id = entry.summary.id;
            if entry.summary.group == Group::Active {
                loaded.push((id, store.load(id)));
            }
        }
        opened = Some((store.listing(), store.profiles().to_vec()));
        store
    });
    let left = carry_out_and(&mut store, orders, &mut loaded);
    let status = store.status();
    let hopeless = matches!(status, Status::ReadOnly(_));
    let report = Report {
        status,
        unsaved: !hopeless && (store.unsaved() || !left.is_empty()),
        entries: store.entries(),
        opened,
        loaded,
    };
    Done { store, report, left }
}

fn carry_out(store: &mut Store, orders: Vec<Order>) {
    carry_out_and(store, orders, &mut Vec::new());
}

/// Returns what has to be tried again.
fn carry_out_and(
    store: &mut Store,
    orders: Vec<Order>,
    loaded: &mut Vec<(Id, Result<Session, Error>)>,
) -> Vec<Order> {
    let mut left = Vec::new();
    for order in orders {
        // One that has failed just now would come after the newer one.
        left.retain(|old| !order.replaces(old));
        let result = match &order {
            Order::Keep(session) => match store.write(session) {
                Err(Error::Unknown) => store.create(session),
                result => result,
            },
            Order::Load(id) => {
                loaded.push((*id, store.load(*id)));
                Ok(())
            }
            Order::Delete(id) => store.delete(*id),
            Order::SaveProfile(profile) => store.save_profile(profile.clone()),
            Order::DeleteProfile(id) => store.delete_profile(*id),
            Order::Shorten(id, now) => {
                let shortened = store.clear_history(*id, *now);
                // The turns can be gone in spite of an error.
                loaded.push((*id, shortened.or_else(|_| store.load(*id))));
                Ok(())
            }
            Order::Retry => store.retry(),
        };
        let Err(error) = result else { continue };
        // Entered and deleted before it ever got to the disk
        if matches!((&order, error), (Order::Delete(_) | Order::DeleteProfile(_), Error::Unknown)) {
            continue;
        }
        warn!("My Cube could not be stored: {error:?}");
        if matches!(store.status(), Status::ReadOnly(_)) {
            // The learner knows, and nothing would come of trying again.
            continue;
        }
        // The store has some of it already and goes on by itself.
        let find = |id| store.entries().into_iter().find(|entry| entry.summary.id == id);
        let again = match &order {
            Order::Keep(session) => !find(session.id()).is_some_and(|entry| entry.unsaved),
            Order::Delete(id) => find(*id).is_some(),
            Order::SaveProfile(profile) => !store.profiles().contains(profile),
            Order::DeleteProfile(id) => store.profiles().iter().any(|p| p.id == *id),
            Order::Load(_) | Order::Shorten(..) | Order::Retry => false,
        };
        if again {
            left.push(order);
        }
    }
    left
}

/// Reads the cubes from last time, beside everything else that starts.
pub fn open(mut shelf: ResMut<Shelf>, mut workspace: ResMut<Workspace>) {
    if shelf.folder.is_some() {
        workspace.wait();
        shelf.start();
    }
}

pub fn run(mut shelf: ResMut<Shelf>, mut workspace: ResMut<Workspace>) {
    if workspace.has_orders() {
        let kept = shelf.exists();
        // The page does not depend on this.
        for order in std::mem::take(&mut workspace.bypass_change_detection().orders) {
            if kept {
                shelf.take(order);
            }
        }
    }
    if let Some(job) = &mut shelf.job {
        let Some(done) = block_on(poll_once(job)) else { return };
        let report = shelf.collect(done);
        workspace.receive(report);
    }
    if !shelf.waiting.is_empty() {
        shelf.start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physical::Name;
    use crate::storage::{FAIL, Point};

    /// The first order fails while a newer one is already waiting behind it.
    #[test]
    fn what_failed_first_never_undoes_what_came_after_it() {
        let folder = std::env::temp_dir().join(format!("rubiccube-shelf-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut store = Store::open(&folder);
        let first = Profile {
            id: Id::fresh(),
            name: Name::new("First").unwrap(),
            scheme: acquisition::Scheme::default(),
            hold: acquisition::hold(cube::Face::U, cube::Face::F).unwrap(),
            created_at: 7,
        };
        let second = Profile { name: Name::new("Second").unwrap(), ..first.clone() };
        let mut run = |last: Order| {
            FAIL.set(Some(Point::Write));
            let orders = vec![Order::SaveProfile(first.clone()), last];
            let left = carry_out_and(&mut store, orders, &mut Vec::new());
            assert_eq!(FAIL.get(), None, "the first one has failed");
            assert!(left.is_empty(), "{left:?}");
            carry_out(&mut store, left);
            store.profiles().to_vec()
        };
        assert_eq!(run(Order::SaveProfile(second.clone())), [second]);
        assert_eq!(run(Order::DeleteProfile(first.id)), []);
        drop(store);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
