//! Containers for any type: a search tree, a list in one block of memory, and a store that forgets what was used longest
//! ago. What they share is a trait, so that the same check runs over all of them.

use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::hash::Hash;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

trait Store<K, V> {
    fn put(&mut self, key: K, value: V) -> Option<V>;

    fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Ord + Hash + ?Sized;

    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<K: Ord, V> Store<K, V> for BTreeMap<K, V> {
    fn put(&mut self, key: K, value: V) -> Option<V> {
        self.insert(key, value)
    }

    fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Ord + Hash + ?Sized,
    {
        BTreeMap::get(self, key)
    }

    fn len(&self) -> usize {
        BTreeMap::len(self)
    }
}

/// A search tree whose nodes own their children.
#[derive(Debug, Clone)]
struct Tree<K, V> {
    root: Link<K, V>,
    count: usize,
}

type Link<K, V> = Option<Box<Node<K, V>>>;

#[derive(Debug, Clone)]
struct Node<K, V> {
    key: K,
    value: V,
    left: Link<K, V>,
    right: Link<K, V>,
}

impl<K, V> Default for Tree<K, V> {
    fn default() -> Self {
        Tree { root: None, count: 0 }
    }
}

impl<K: Ord, V> Tree<K, V> {
    fn height(&self) -> usize {
        fn of<K, V>(link: &Link<K, V>) -> usize {
            link.as_ref().map_or(0, |node| 1 + of(&node.left).max(of(&node.right)))
        }
        of(&self.root)
    }

    fn iter(&self) -> InOrder<'_, K, V> {
        let mut all = InOrder { waiting: Vec::with_capacity(self.count) };
        all.descend(&self.root);
        all
    }
}

impl<K: Ord, V> Store<K, V> for Tree<K, V> {
    fn put(&mut self, key: K, value: V) -> Option<V> {
        let mut link = &mut self.root;
        while let Some(node) = link {
            link = match key.cmp(&node.key) {
                std::cmp::Ordering::Less => &mut node.left,
                std::cmp::Ordering::Greater => &mut node.right,
                std::cmp::Ordering::Equal => return Some(std::mem::replace(&mut node.value, value)),
            };
        }
        *link = Some(Box::new(Node { key, value, left: None, right: None }));
        self.count += 1;
        None
    }

    fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Ord + Hash + ?Sized,
    {
        let mut link = &self.root;
        while let Some(node) = link {
            link = match key.cmp(node.key.borrow()) {
                std::cmp::Ordering::Less => &node.left,
                std::cmp::Ordering::Greater => &node.right,
                std::cmp::Ordering::Equal => return Some(&node.value),
            };
        }
        None
    }

    fn len(&self) -> usize {
        self.count
    }
}

/// Walks through a tree from the smallest key to the largest.
struct InOrder<'t, K, V> {
    waiting: Vec<&'t Node<K, V>>,
}

impl<'t, K, V> InOrder<'t, K, V> {
    fn descend(&mut self, mut link: &'t Link<K, V>) {
        while let Some(node) = link {
            self.waiting.push(node);
            link = &node.left;
        }
    }
}

impl<'t, K, V> Iterator for InOrder<'t, K, V> {
    type Item = (&'t K, &'t V);

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.waiting.pop()?;
        self.descend(&node.right);
        Some((&node.key, &node.value))
    }
}

impl<'t, K: Ord, V> IntoIterator for &'t Tree<K, V> {
    type Item = (&'t K, &'t V);
    type IntoIter = InOrder<'t, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<K: Ord, V> FromIterator<(K, V)> for Tree<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(pairs: I) -> Self {
        let mut tree = Tree::default();
        tree.extend(pairs);
        tree
    }
}

impl<K: Ord, V> Extend<(K, V)> for Tree<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, pairs: I) {
        for (key, value) in pairs {
            self.put(key, value);
        }
    }
}

/// Says where something lies in an arena, and remembers of which type it is.
struct Id<T> {
    at: u32,
    of: PhantomData<fn() -> T>,
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
    }
}

struct Arena<T> {
    all: Vec<T>,
}

impl<T> Arena<T> {
    const fn new() -> Self {
        Arena { all: Vec::new() }
    }

    fn add(&mut self, new: T) -> Id<T> {
        let at = u32::try_from(self.all.len()).expect("an arena holds fewer than four billion values");
        self.all.push(new);
        Id { at, of: PhantomData }
    }
}

impl<T> Index<Id<T>> for Arena<T> {
    type Output = T;

    fn index(&self, id: Id<T>) -> &T {
        &self.all[id.at as usize]
    }
}

impl<T> IndexMut<Id<T>> for Arena<T> {
    fn index_mut(&mut self, id: Id<T>) -> &mut T {
        &mut self.all[id.at as usize]
    }
}

struct Entry<K, V> {
    key: K,
    value: V,
    newer: Option<Id<Entry<K, V>>>,
    older: Option<Id<Entry<K, V>>>,
}

/// Keeps so many values, and gives up the one that nobody has asked for the longest.
struct Recent<K, V> {
    room: usize,
    places: HashMap<K, Id<Entry<K, V>>>,
    entries: Arena<Entry<K, V>>,
    newest: Option<Id<Entry<K, V>>>,
    oldest: Option<Id<Entry<K, V>>>,
}

impl<K: Clone + Eq + Hash, V> Recent<K, V> {
    fn new(room: usize) -> Self {
        assert!(room > 0, "a store without any room is of no use");
        Recent { room, places: HashMap::with_capacity(room), entries: Arena::new(), newest: None, oldest: None }
    }

    fn unlink(&mut self, id: Id<Entry<K, V>>) {
        let (newer, older) = (self.entries[id].newer.take(), self.entries[id].older.take());
        match newer {
            Some(newer) => self.entries[newer].older = older,
            None => self.newest = older,
        }
        match older {
            Some(older) => self.entries[older].newer = newer,
            None => self.oldest = newer,
        }
    }

    fn link_in_front(&mut self, id: Id<Entry<K, V>>) {
        self.entries[id].older = self.newest;
        if let Some(newest) = self.newest.replace(id) {
            self.entries[newest].newer = Some(id);
        }
        self.oldest.get_or_insert(id);
    }

    fn ask(&mut self, key: &K) -> Option<&mut V> {
        let id = *self.places.get(key)?;
        self.unlink(id);
        self.link_in_front(id);
        Some(&mut self.entries[id].value)
    }

    fn keep(&mut self, key: K, value: V) -> Option<(K, V)> {
        if let Some(known) = self.ask(&key) {
            return Some((key, std::mem::replace(known, value)));
        }
        let (id, given_up) = match self.oldest.filter(|_| self.places.len() == self.room) {
            Some(oldest) => {
                self.unlink(oldest);
                let old = std::mem::replace(
                    &mut self.entries[oldest],
                    Entry { key: key.clone(), value, newer: None, older: None },
                );
                self.places.remove(&old.key);
                (oldest, Some((old.key, old.value)))
            }
            None => (self.entries.add(Entry { key: key.clone(), value, newer: None, older: None }), None),
        };
        self.places.insert(key, id);
        self.link_in_front(id);
        given_up
    }
}

fn check<S>(name: &str, mut store: S) -> usize
where
    S: Store<String, usize>,
{
    let words = "the quick brown fox jumps over the lazy dog and the cat";
    for word in words.split(' ') {
        let known = store.get(word).copied().unwrap_or(0);
        store.put(word.to_owned(), known + 1);
    }
    println!("{name}: {} words, `the` {:?} times, `cow` {:?}", store.len(), store.get("the"), store.get("cow"));
    if store.is_empty() { 0 } else { store.len() }
}

fn largest<'a, T, I>(all: I) -> Option<&'a T>
where
    T: PartialOrd + Debug + 'a,
    I: IntoIterator<Item = &'a T>,
{
    all.into_iter().fold(None, |best, one| match best {
        Some(best) if best >= one => Some(best),
        _ => Some(one),
    })
}

pub fn main() {
    assert_eq!(check("ours", Tree::default()), check("theirs", BTreeMap::new()));

    let squares: Tree<i64, String> =
        [5, 2, 8, 1, 9, 3].into_iter().map(|n| (n, format!("{n} times {n} is {}", n * n))).collect();
    for (at, (key, text)) in (&squares).into_iter().enumerate() {
        println!("{at}: {key} -> {text}");
    }
    let keys: Vec<&i64> = squares.iter().map(|(key, _)| key).collect();
    println!("height {}, largest {:?}, sorted {}", squares.height(), largest(keys.iter().copied()), keys.is_sorted());

    let mut recent = Recent::new(3);
    for (at, name) in ["a", "b", "c", "a", "d", "e", "a"].into_iter().enumerate() {
        match recent.keep(name, at) {
            Some((old, value)) if old == name => println!("{name} was {value} and is {at} now"),
            Some((old, value)) => println!("{old} with {value} makes room for {name}"),
            None => println!("{name} is new"),
        }
    }
    if let Some(value) = recent.ask(&"e") {
        *value *= 10;
    }
    let [e, b] = ["e", "b"].map(|name| recent.ask(&name).copied());
    println!("e is {e:?}, b is {b:?}");
}
