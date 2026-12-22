//! Splitting long content into pages that fit the screen. Pure, so it is
//! tested without a terminal.

/// One page of a list of lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<'a, T> {
    /// The lines on this page.
    pub lines: &'a [T],
    /// This page, counting from 1.
    pub page: usize,
    /// Number of pages, at least 1 even when empty.
    pub pages: usize,
}

impl<T> Page<'_, T> {
    /// "page 2 of 3", shown under a paged view.
    pub fn summary(&self) -> String {
        format!("page {} of {}", self.page, self.pages)
    }
}

/// Number of pages `total` lines need at `per_page` lines each.
pub fn page_count(total: usize, per_page: usize) -> usize {
    total.div_ceil(per_page.max(1)).max(1)
}

/// Page `page` (from 1, clamped to the valid range) of `lines`, with `per_page` lines a page.
pub fn paginate<T>(lines: &[T], page: usize, per_page: usize) -> Page<'_, T> {
    let per_page = per_page.max(1);
    let pages = page_count(lines.len(), per_page);
    let page = page.clamp(1, pages);
    let start = ((page - 1) * per_page).min(lines.len());
    let end = (start + per_page).min(lines.len());
    Page { lines: &lines[start..end], page, pages }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(n: usize) -> Vec<String> {
        (1..=n).map(|i| format!("line {i}")).collect()
    }

    #[test]
    fn splits_and_clamps() {
        let all = lines(45);
        let first = paginate(&all, 1, 20);
        assert_eq!((first.lines.len(), first.pages), (20, 3));
        let last = paginate(&all, 3, 20);
        assert_eq!(last.lines.len(), 5);
        assert_eq!(last.page, last.pages, "the last page is the last one");
        assert_eq!(paginate(&all, 99, 20).page, 3, "past the end clamps");
        assert_eq!(paginate(&all, 0, 20).page, 1, "before the start clamps");
    }

    #[test]
    fn empty_and_zero_sizes_do_not_panic() {
        let none: Vec<String> = Vec::new();
        let page = paginate(&none, 1, 10);
        assert_eq!((page.lines.len(), page.pages, page.page), (0, 1, 1));
        assert_eq!(paginate(&lines(3), 1, 0).lines.len(), 1, "a zero size counts as one");
    }

    #[test]
    fn summary_reads_as_a_position() {
        assert_eq!(paginate(&lines(45), 2, 20).summary(), "page 2 of 3");
    }
}
