use yew::prelude::*;

#[derive(Clone)]
pub struct ChartData<T: Clone + 'static> {
    state: UseStateHandle<Vec<T>>,
}

impl<T: Clone + PartialEq + 'static> PartialEq for ChartData<T> {
    fn eq(&self, other: &Self) -> bool {
        // Compare by value, not by handle identity — so ContextProvider
        // notifies subscribers when contents change, not on every render.
        **self.state == **other.state
    }
}

impl<T: Clone + std::fmt::Debug + 'static> std::fmt::Debug for ChartData<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChartData")
            .field("len", &self.state.len())
            .finish()
    }
}

impl<T: Clone + 'static> ChartData<T> {
    pub fn append(&self, item: T) {
        let mut v = (*self.state).clone();
        v.push(item);
        self.state.set(v);
    }

    pub fn extend(&self, items: impl IntoIterator<Item = T>) {
        let mut v = (*self.state).clone();
        v.extend(items);
        self.state.set(v);
    }

    pub fn update_at(&self, index: usize, item: T) {
        let mut v = (*self.state).clone();
        if let Some(slot) = v.get_mut(index) {
            *slot = item;
            self.state.set(v);
        }
    }

    pub fn update_last(&self, item: T) {
        let mut v = (*self.state).clone();
        if let Some(last) = v.last_mut() {
            *last = item;
            self.state.set(v);
        }
    }

    pub fn set(&self, items: Vec<T>) {
        self.state.set(items);
    }

    pub fn remove_at(&self, index: usize) {
        let mut v = (*self.state).clone();
        if index < v.len() {
            v.remove(index);
            self.state.set(v);
        }
    }

    pub fn clear(&self) {
        if !self.state.is_empty() {
            self.state.set(Vec::new());
        }
    }

    pub fn retain_last(&self, n: usize) {
        let mut v = (*self.state).clone();
        if v.len() > n {
            let drain_to = v.len() - n;
            v.drain(..drain_to);
            self.state.set(v);
        }
    }

    pub fn len(&self) -> usize {
        self.state.len()
    }

    pub fn is_empty(&self) -> bool {
        self.state.is_empty()
    }

    /// Returns an owned clone of the current data.
    /// Pass this to chart props: `<BarChart data={data.get()} />`.
    pub fn get(&self) -> Vec<T> {
        (*self.state).clone()
    }
}

#[hook]
pub fn use_chart_data<T: Clone + 'static>(initial: Vec<T>) -> ChartData<T> {
    ChartData {
        state: use_state(|| initial),
    }
}
