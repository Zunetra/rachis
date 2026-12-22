//! Cursor pages, walked the way a list endpoint would.

use rachis_api::{Page, PageQuery};

// Stands in for `WHERE id > $1 ORDER BY id LIMIT $2`.
fn fetch(after: Option<u32>, limit: i64) -> Vec<u32> {
    return (1..=5).filter(|id| after.is_none_or(|after| *id > after)).take(limit as usize).collect();
}

#[test]
fn every_item_appears_once_and_the_last_page_has_no_cursor() {
    let mut query = PageQuery { limit: Some(2), cursor: None };
    let mut seen = Vec::new();
    let mut pages = 0;
    loop {
        let request = query.resolve::<u32>(20, 100).unwrap();
        let page = Page::from_rows(fetch(request.after, request.fetch_limit()), request.limit, |id| *id).unwrap();
        pages += 1;
        seen.extend(page.items);
        match page.next_cursor {
            Some(cursor) => query.cursor = Some(cursor),
            None => break,
        }
    }
    assert_eq!(seen, [1, 2, 3, 4, 5]);
    assert_eq!(pages, 3);
}

#[test]
fn a_full_last_page_has_no_cursor() {
    let page = Page::from_rows(vec![1, 2], 2, |id| *id).unwrap();
    assert_eq!(page.next_cursor, None);
    let empty = Page::from_rows(Vec::<u32>::new(), 2, |id| *id).unwrap();
    assert_eq!(empty, Page { items: vec![], next_cursor: None });
}

#[test]
fn cursors_carry_several_values() {
    let rows = vec![("2026-12-22T10:00:00Z", 7), ("2026-12-22T09:00:00Z", 6)];
    let page = Page::from_rows(rows, 1, |(at, id)| (at.to_string(), *id)).unwrap();
    let query = PageQuery { limit: None, cursor: page.next_cursor };
    let request = query.resolve::<(String, i32)>(20, 100).unwrap();
    assert_eq!(request.after, Some(("2026-12-22T10:00:00Z".to_string(), 7)));
    assert_eq!(request.limit, 20);
}

#[test]
fn bad_limits_and_cursors_are_400s() {
    for limit in [0, 101] {
        let query = PageQuery { limit: Some(limit), cursor: None };
        assert_eq!(query.resolve::<u32>(20, 100).unwrap_err().status_code(), 400);
    }
    for cursor in ["", "abc", "zz", "é1", "22"] {
        let query = PageQuery { limit: None, cursor: Some(cursor.into()) };
        assert_eq!(query.resolve::<u32>(20, 100).unwrap_err().status_code(), 400, "cursor {:?}", cursor);
    }
}
