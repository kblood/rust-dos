use crate::Report;
use std::alloc::{Layout, alloc_zeroed, dealloc, realloc};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicPtr, AtomicU8, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Condvar, LazyLock, Mutex, Once, OnceLock, RwLock, mpsc};

fn heap() -> bool {
    let mut held: Vec<(Vec<u8>, u8)> = Vec::new();
    let mut seed = 77u32;
    for i in 0..3000u32 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        if held.len() > 100 || (seed >> 28 == 0 && !held.is_empty()) {
            let (v, tag) = held.swap_remove(seed as usize % held.len());
            if v.iter().any(|&b| b != tag) {
                return false;
            }
        } else {
            held.push((vec![i as u8; (seed >> 20) as usize * if i % 50 == 0 { 100 } else { 1 }], i as u8));
        }
        if let Some((v, tag)) = held.last_mut() {
            v.resize(v.len() + 33, *tag);
        }
    }
    held.iter().all(|(v, tag)| v.iter().all(|b| b == tag))
}

fn alignment() -> bool {
    (0..13).all(|shift| {
        let layout = Layout::from_size_align(100, 1 << shift).unwrap();
        // SAFETY: allocated and freed with the same layout, the bytes are inside.
        unsafe {
            let p = alloc_zeroed(layout);
            let good = p as usize % layout.align() == 0 && *p.add(99) == 0;
            *p.add(99) = 5;
            let p = realloc(p, layout, 5000);
            let good = good && p as usize % layout.align() == 0 && *p.add(99) == 5;
            dealloc(p, Layout::from_size_align(5000, 1 << shift).unwrap());
            good
        }
    })
}

pub fn run(r: &mut Report) {
    r.check("heap with 3000 random blocks", heap());
    r.check("alignment up to 4096, also after growing", alignment());
    r.check("a huge request fails politely", std::hint::black_box(&mut Vec::<u8>::new()).try_reserve(isize::MAX as usize - 10).is_err());
    let big = vec![7u8; 8 << 20];
    r.check("8 MB in one piece", big.iter().map(|&b| b as u64).sum::<u64>() == 7 << 23);

    let mut buf = [0u8; 300];
    let good = (0..40).all(|n| {
        (0..n + 200).for_each(|i| buf[i] = i as u8);
        buf.copy_within(3..n + 3, 7); // backwards
        let a = (0..n).all(|i| buf[7 + i] == (3 + i) as u8);
        (0..n + 200).for_each(|i| buf[i] = i as u8);
        buf.copy_within(7..n + 7, 3); // forwards
        a && (0..n).all(|i| buf[3 + i] == (7 + i) as u8) && buf[..n] == buf.to_vec()[..n]
    });
    r.check("overlapping copies", good);

    let map: HashMap<String, usize> = (0..1000).map(|i| (format!("k{i}"), i)).collect();
    r.check("HashMap", map.len() == 1000 && (0..1000).all(|i| map[&format!("k{i}")] == i));
    let tree: BTreeMap<_, _> = (0..1000u32).map(|i| (i.wrapping_mul(2654435761), i)).collect();
    r.check("BTreeMap", tree.keys().is_sorted() && tree.len() == 1000);
    let mut heap: BinaryHeap<_> = [3, 9, 1, 7].into();
    let mut queue: VecDeque<_> = (0..10).collect();
    queue.rotate_left(3);
    let set: HashSet<char> = "hello dos".chars().collect();
    r.same("BinaryHeap, VecDeque, HashSet", (heap.pop(), queue[9], set.len()), (Some(9), 2, 7));
    let mut v: Vec<u32> = (0..5000u32).map(|i| i.wrapping_mul(2654435761) >> 7).collect();
    let mut w = v.clone();
    v.sort();
    w.sort_unstable_by(|a, b| b.cmp(a));
    w.reverse();
    r.check("sorting", v.is_sorted() && v == w);
    r.same("text", ("Smørrebrød".to_uppercase(), "a,b,,c".split(',').count(), "dos".repeat(2)), ("SMØRREBRØD".into(), 4, "dosdos".into()));

    let (a8, a32, a64) = (AtomicU8::new(250), AtomicU32::new(1), AtomicU64::new(u32::MAX as u64));
    a8.fetch_add(10, SeqCst);
    let swapped = a32.compare_exchange(1, 5, AcqRel, Acquire);
    let kept = a32.compare_exchange(1, 6, AcqRel, Acquire);
    a64.fetch_add(1, Relaxed);
    let signed = AtomicI64::new(-5);
    signed.fetch_max(3, SeqCst);
    r.same(
        "atomics",
        (a8.load(SeqCst), swapped, kept, a64.load(SeqCst), signed.swap(9, SeqCst), AtomicBool::new(true).fetch_not(SeqCst), AtomicPtr::<u8>::default().load(SeqCst).is_null()),
        (4, Ok(1), Err(5), 1 << 32, 3, true, true),
    );
    static ONCE: Once = Once::new();
    static CELL: OnceLock<u32> = OnceLock::new();
    static LAZY: LazyLock<Mutex<Vec<u32>>> = LazyLock::new(|| Mutex::new(vec![1, 2]));
    let mut calls = 0;
    ONCE.call_once(|| calls += 1);
    ONCE.call_once(|| calls += 1);
    LAZY.lock().unwrap().push(3);
    let length = LAZY.lock().unwrap().len();
    r.same("Once, OnceLock, LazyLock, Mutex", (calls, *CELL.get_or_init(|| 8), length, LAZY.try_lock().is_ok()), (1, 8, 3, true));
    let lock = RwLock::new(1);
    let (one, two) = (lock.read().unwrap(), lock.read().unwrap());
    let blocked = lock.try_write().is_err();
    let sum = *one + *two;
    drop((one, two));
    *lock.write().unwrap() += 1;
    Condvar::new().notify_all();
    r.same("RwLock, Condvar", (sum, blocked, *lock.read().unwrap()), (2, true, 2));
    let (send, receive) = mpsc::channel();
    (0..100).for_each(|i| send.send(i).unwrap());
    drop(send);
    r.same("channel", receive.iter().sum::<i32>(), 4950);

    thread_local! { static LOCAL: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) }; }
    LOCAL.with_borrow_mut(|l| l.push(4));
    let drops = Rc::new(Cell::new(0));
    struct Count(Rc<Cell<u32>>);
    impl Drop for Count {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let shapes: Vec<Box<dyn Fn(u32) -> u32>> = (0..5u32).map(|i| { let c = Count(drops.clone()); Box::new(move |x| { let _ = &c; x * i }) as _ }).collect();
    let sum: u32 = shapes.iter().map(|f| f(10)).sum();
    drop(shapes);
    r.same("thread_local, closures, Drop", (LOCAL.with_borrow(|l| l[0]), sum, drops.get()), (4, 100, 5));
    let shared = Arc::new(5);
    r.same("Arc", (Arc::strong_count(&shared.clone()), *shared), (2, 5));
}
