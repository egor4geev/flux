//! The order of operations without an app: the steps are polled by hand, and each one ends
//! when the test says so.
use super::super::Pending;
use super::{storage, tests::offline};
use crate::{
    membership::{Membership, MembershipError},
    model::membership::fixtures::{claims, key, sign},
};
use std::{
    cell::{Cell, RefCell},
    future::poll_fn,
    path::Path,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll, Waker},
};

type Step = Pin<Box<dyn Future<Output = ()>>>;
type Outcome = Result<Option<Membership>, MembershipError>;

fn poll(steps: &mut [Step], done: &mut [bool]) {
    let mut cx = Context::from_waker(Waker::noop());
    // A finished step lets the one queued after it go on, whatever the polling order.
    for _ in 0..steps.len() {
        for (step, done) in steps.iter_mut().zip(done.iter_mut()) {
            *done = *done || step.as_mut().poll(&mut cx).is_ready();
        }
    }
}

async fn wait(open: Rc<Cell<bool>>) {
    poll_fn(move |_| match open.get() {
        true => Poll::Ready(()),
        false => Poll::Pending,
    })
    .await
}

fn disk(operation: &str, path: &Path) -> Outcome {
    let certificate = sign(claims());
    match operation {
        "init" => Ok(offline(path).load()),
        "confirm" => {
            storage::save(path, &certificate).map_err(|_| MembershipError::Storage)?;
            certificate.verify(&key(), None).map(Some)
        }
        "unlink" => offline(path).remove().map(|()| None),
        _ => panic!("unknown operation {operation}"),
    }
}

/// Starts the operations in the given order and lets them end in another one. Returns whether
/// the membership is on screen, on disk, and what was on screen after each step.
fn run(
    operations: &[&'static str],
    ends: &[usize],
    saved: bool,
    slow_answer: bool,
    view_open: bool,
) -> (bool, bool, Vec<bool>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("beta-badge.json");
    if saved {
        storage::save(&path, &sign(claims())).unwrap();
    }
    let shown = Rc::new(RefCell::new(None::<Membership>));
    let history = Rc::new(RefCell::new(Vec::new()));
    let mut pending = Pending::default();
    let (mut steps, mut receivers, mut gates) = (Vec::<Step>::new(), Vec::new(), Vec::new());
    for &operation in operations {
        let open = Rc::new(Cell::new(false));
        gates.push(open.clone());
        let path = path.clone();
        let (shown, history) = (shown.clone(), history.clone());
        let (step, receiver) = pending.push(
            async move {
                // Either the work itself is late, or only its answer.
                if slow_answer {
                    let result = disk(operation, &path);
                    wait(open).await;
                    result
                } else {
                    wait(open).await;
                    disk(operation, &path)
                }
            },
            move |member: &Option<Membership>| {
                *shown.borrow_mut() = member.clone();
                history.borrow_mut().push(member.is_some());
            },
        );
        steps.push(Box::pin(step));
        if view_open {
            receivers.push(receiver);
        }
    }
    let mut done = vec![false; steps.len()];
    poll(&mut steps, &mut done);
    for &end in ends {
        gates[end].set(true);
        poll(&mut steps, &mut done);
    }
    assert!(done.iter().all(|done| *done));
    for mut receiver in receivers {
        assert!(receiver.try_recv().unwrap().unwrap().is_ok());
    }
    let shown = shown.borrow().is_some();
    (shown, path.exists(), history.take())
}

fn permutations(count: usize) -> Vec<Vec<usize>> {
    if count == 0 {
        return vec![vec![]];
    }
    let shorter = permutations(count - 1);
    (0..count)
        .flat_map(|at| {
            shorter.iter().map(move |rest| {
                let mut order = rest.clone();
                order.insert(at, count - 1);
                order
            })
        })
        .collect()
}

#[test]
fn operations_apply_in_call_order_however_they_end() {
    for (operations, saved, expected) in [
        // Startup that ends after the activation must not wipe the new membership.
        (&["init", "confirm"][..], false, &[false, true][..]),
        (&["init", "confirm"], true, &[true, true]),
        (&["confirm", "init"], false, &[true, true]),
        (&["init", "unlink"], true, &[true, false]),
        // A late activation must not come back after the unlink.
        (&["confirm", "unlink"], false, &[true, false]),
        (&["unlink", "confirm"], true, &[false, true]),
        (&["init", "confirm", "unlink"], false, &[false, true, false]),
        (&["init", "unlink", "confirm"], true, &[true, false, true]),
        (
            &["confirm", "unlink", "confirm"],
            false,
            &[true, false, true],
        ),
    ] {
        for ends in permutations(operations.len()) {
            for (slow_answer, view_open) in
                [(true, true), (true, false), (false, true), (false, false)]
            {
                let last = expected[expected.len() - 1];
                assert_eq!(
                    run(operations, &ends, saved, slow_answer, view_open),
                    (last, last, expected.to_vec()),
                    "{operations:?} ending as {ends:?}, slow answer: {slow_answer}"
                );
            }
        }
    }
}

#[test]
fn a_failed_operation_changes_nothing_and_does_not_block_the_next() {
    let mut pending = Pending::default();
    let applied = Rc::new(Cell::new(0));
    let (failed, mut failure) = pending
        .push(async { Err::<(), _>(MembershipError::Storage) }, |_| {
            panic!("a failure was applied")
        });
    let (dropped, _) = pending.push(async { Ok(()) }, |_| panic!("a dropped step was applied"));
    let count = applied.clone();
    let (next, mut success) = pending.push(async { Ok(()) }, move |_| count.set(1));
    drop(dropped);
    let mut steps: [Step; 2] = [Box::pin(next), Box::pin(failed)];
    let mut done = [false; 2];
    poll(&mut steps, &mut done);
    assert_eq!(done, [true; 2]);
    assert_eq!(applied.get(), 1);
    assert_eq!(failure.try_recv(), Ok(Some(Err(MembershipError::Storage))));
    assert_eq!(success.try_recv(), Ok(Some(Ok(()))));
}
