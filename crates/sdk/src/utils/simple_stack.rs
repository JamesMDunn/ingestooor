pub struct SimpleStack<T> {
    items: Vec<T>,
}

impl<T> Default for SimpleStack<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> SimpleStack<T> {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, item: T) {
        self.items.push(item);
    }

    pub fn pop(&mut self) -> Option<T> {
        self.items.pop()
    }

    pub fn current(&self) -> Option<&T> {
        self.items.last()
    }

    pub fn length(&self) -> usize {
        self.items.len()
    }
}
