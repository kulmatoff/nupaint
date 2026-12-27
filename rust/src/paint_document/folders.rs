use super::*;

// Bottom-to-top postorder: every folder immediately follows its descendants.
// Moving a subtree is a single slice operation, including nested folders.
pub(super) const MAX_DEPTH: usize = 32;
impl PaintDocument {
    pub(crate) fn depth(&self, i: usize) -> usize {
        self.state.layers[i].depth
    }
    pub(crate) fn folder(&self, i: usize) -> bool {
        self.state.layers[i].folder
    }
    pub(crate) fn clipped(&self, i: usize) -> bool {
        self.state.layers[i].clipped
    }
    // A clipping chain cannot cross the bottom edge of a folder.
    pub(super) fn release_orphan_clips(&mut self) {
        let mut previous = None;
        for l in &mut self.state.layers {
            if previous.is_none_or(|depth| depth < l.depth) && !l.folder {
                l.clipped = false;
            }
            previous = Some(l.depth);
        }
        for i in 0..self.state.layers.len() {
            if self.folder(i) && self.clipped(i) && self.neighbor(i, false).is_none() {
                self.state.layers[i].clipped = false;
            }
        }
    }
    pub(crate) fn collapsed(&self, i: usize) -> bool {
        self.state.layers[i].collapsed
    }
    pub(crate) fn parent_index(&self, i: usize) -> Option<usize> {
        let depth = self.depth(i);
        if depth == 0 {
            return None;
        }
        (i + 1..self.state.layers.len()).find(|&j| self.depth(j) < depth)
    }
    pub(super) fn first(&self, i: usize) -> usize {
        if !self.folder(i) {
            return i;
        }
        let mut j = i;
        while j > 0 && self.depth(j - 1) > self.depth(i) {
            j -= 1;
        }
        j
    }
    pub(super) fn ancestors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.parent_index(i), move |&j| self.parent_index(j))
    }
    pub(crate) fn row_visible(&self, i: usize) -> bool {
        !self.ancestors(i).any(|j| self.collapsed(j))
    }
    pub(super) fn displayed(&self, i: usize) -> bool {
        self.state.layers[i].visible && self.ancestors(i).all(|j| self.state.layers[j].visible)
    }
    pub(crate) fn targeted(&self, i: usize) -> bool {
        self.chosen(i) || self.ancestors(i).any(|j| self.chosen(j))
    }
    pub(super) fn roots(&self) -> Vec<usize> {
        self.targets()
            .into_iter()
            .filter(|&i| !self.ancestors(i).any(|j| self.chosen(j)))
            .collect()
    }
    pub(super) fn insertion(&mut self) -> (usize, usize) {
        let i = self.state.selected;
        if self.folder(i) {
            self.state.layers[i].collapsed = false;
            (i, self.depth(i) + 1)
        } else {
            (i + 1, self.depth(i))
        }
    }
    pub(super) fn insert_empty(&mut self, name: String) {
        let (i, depth) = self.insertion();
        let mut new = layer(name, false, self.width, self.height);
        new.depth = depth;
        self.state.layers.insert(i, new);
        self.select_layer(i as i32);
    }
    pub(crate) fn neighbor(&self, i: usize, up: bool) -> Option<usize> {
        let j = if up {
            (i + 1..self.state.layers.len()).find(|&j| self.depth(j) <= self.depth(i))?
        } else {
            self.first(i).checked_sub(1)?
        };
        (self.depth(j) == self.depth(i)).then_some(j)
    }
    // zone -1 places above a sibling, 0 inside a folder, 1 below a sibling.
    fn relocate(&mut self, roots: &[usize], target: usize, zone: i32) {
        if roots.is_empty()
            || target >= self.state.layers.len()
            || (zone == 0 && !self.folder(target))
        {
            return;
        }
        let depth = self.depth(target) + usize::from(zone == 0);
        let dest = match zone {
            -1 => target + 1,
            0 => target,
            _ => self.first(target),
        };
        let mut moved = Vec::new();
        let mut ranges = Vec::new();
        let mut offset = 0;
        for &root in roots {
            let range = self.first(root)..root + 1;
            if range.contains(&target) {
                return;
            }
            if range.end <= dest {
                offset += range.len();
            }
            for mut l in self.state.layers[range.clone()].iter().cloned() {
                l.depth = l.depth - self.depth(root) + depth;
                if l.depth + usize::from(l.folder) > MAX_DEPTH {
                    return;
                }
                moved.push(l);
            }
            ranges.push(range);
        }
        self.begin_action();
        if zone == 0 {
            self.state.layers[target].collapsed = false;
        }
        for range in ranges.into_iter().rev() {
            self.state.layers.drain(range);
        }
        let start = dest - offset;
        let last = start + moved.len() - 1;
        self.state.layers.splice(start..start, moved);
        self.select_layer(last as i32);
        for l in &mut self.state.layers[start..last] {
            l.extra = l.depth == depth;
        }
        self.commit_action();
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn toggle_clipping(&mut self, index: i32) {
        let i = index as usize;
        if i >= self.state.layers.len() || self.neighbor(i, false).is_none() {
            return;
        }
        self.begin_action();
        self.state.layers[i].clipped = !self.clipped(i);
        self.commit_action();
    }
    #[func]
    fn add_group(&mut self) {
        if self.roots().len() > 1 {
            self.group_layers(false);
            return;
        }

        let top = self.state.selected;
        let mut folder = layer(
            self.unique("Group 1".into(), None),
            false,
            self.width,
            self.height,
        );
        folder.folder = true;
        folder.depth = self.depth(top);
        if folder.depth >= MAX_DEPTH {
            return;
        }
        self.begin_action();
        self.state.layers.insert(top + 1, folder);
        self.select_layer((top + 1) as i32);
        self.commit_action();
    }
    #[func]
    fn fold_group(&mut self, index: i32) {
        let i = index as usize;
        if i >= self.state.layers.len() || !self.folder(i) {
            return;
        }
        let collapse = !self.collapsed(i);
        if collapse && (self.first(i)..i).any(|j| self.chosen(j)) {
            self.select_layer(index);
        }
        self.state.layers[i].collapsed = collapse;
    }
    #[func]
    fn drop_layers(&mut self, source: i32, target: i32, zone: i32) {
        let i = source as usize;
        if i >= self.state.layers.len() {
            return;
        }
        let roots = if self.chosen(i) {
            self.roots()
        } else {
            vec![i]
        };
        self.relocate(&roots, target as usize, zone);
    }
    #[func]
    pub fn move_layer(&mut self, direction: i32) {
        let roots = self.roots();
        let up = direction > 0;
        let edge = if up { *roots.last().unwrap() } else { roots[0] };
        if let Some(target) = self.neighbor(edge, up) {
            self.relocate(&roots, target, if up { -1 } else { 1 });
        }
    }
    #[func]
    fn group_layers(&mut self, remove: bool) {
        let active = self.state.selected;
        if remove {
            let i = if self.folder(active) {
                active
            } else if let Some(i) = self.parent_index(active) {
                i
            } else {
                return;
            };
            let start = self.first(i);
            let depth = self.depth(i);
            self.begin_action();
            self.state.layers.remove(i);
            for l in &mut self.state.layers[start..i] {
                l.depth -= 1;
            }
            if self.state.layers.is_empty() {
                self.state
                    .layers
                    .push(layer("Paint".into(), false, self.width, self.height));
            }
            let index = if i > start {
                i - 1
            } else {
                i.min(self.state.layers.len() - 1)
            };
            self.select_layer(index as i32);
            for l in &mut self.state.layers[start..index] {
                l.extra = l.depth == depth;
            }
            self.commit_action();
            return;
        }
        let roots = self.roots();
        let top = *roots.last().unwrap();
        let depth = self.depth(top);
        let mut contents = Vec::new();
        for &i in &roots {
            for mut l in self.state.layers[self.first(i)..=i].iter().cloned() {
                l.depth = l.depth - self.depth(i) + depth + 1;
                if l.depth + usize::from(l.folder) > MAX_DEPTH {
                    return;
                }
                contents.push(l);
            }
        }
        let mut folder = layer(
            self.unique("Group 1".into(), None),
            false,
            self.width,
            self.height,
        );
        folder.folder = true;
        folder.depth = depth;
        self.begin_action();
        let mut dest = top + 1;
        for &i in roots.iter().rev() {
            let start = self.first(i);
            dest -= i + 1 - start;
            self.state.layers.drain(start..=i);
        }
        self.state.layers.splice(dest..dest, contents);
        self.state.layers.insert(top + 1, folder);
        self.select_layer((top + 1) as i32);
        self.commit_action();
    }
}
