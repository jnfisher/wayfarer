//! An old pack (schema version 1, before the map's places) gets them on load
//! (`WorldPack::ensure_places`): written into the file when it can be, held in memory when it
//! cannot, and a pack that has them is not touched.

mod common;

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rusqlite::types::Value;
use wayfarer_world::{PlacesUpgrade, WorldPack};

const PLACE_TABLES: [&str; 4] = ["places", "sheets", "areas", "exit_misfits"];

/// A copy of the shared pack as `import-world` wrote it before the places: their four tables
/// gone and schema version 1.
fn old_copy(dir: &Path) -> PathBuf {
    let path = dir.join("old.sqlite");
    std::fs::copy(common::pack_path(), &path).unwrap();
    let conn = Connection::open(&path).unwrap();
    for t in PLACE_TABLES {
        conn.execute_batch(&format!("DROP TABLE {t}")).unwrap();
    }
    conn.execute(
        "UPDATE pack_meta SET value = '1' WHERE key = 'schema_version'",
        [],
    )
    .unwrap();
    drop(conn);
    path
}

/// A table's definition and every row, in key order.
fn dump(path: &Path, table: &str) -> (String, Vec<Vec<Value>>) {
    let conn = Connection::open(path).unwrap();
    let sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |r| r.get(0),
        )
        .unwrap();
    let mut st = conn
        .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2, 3"))
        .unwrap();
    let n = st.column_count();
    let rows = st
        .query_map([], |r| (0..n).map(|i| r.get::<_, Value>(i)).collect())
        .unwrap()
        .collect::<Result<Vec<Vec<Value>>, _>>()
        .unwrap();
    (sql, rows)
}

// Copies the shared pack (80 MB) and places its 26,720 rooms: about half a second in a debug
// build.
#[test]
fn an_old_pack_is_upgraded_in_place_to_what_a_fresh_import_holds() {
    let dir = tempfile::tempdir().unwrap();
    let path = old_copy(dir.path());
    assert!(!WorldPack::open(&path).unwrap().has_places());

    let (pack, did) = WorldPack::ensure_places(&path).unwrap();
    let PlacesUpgrade::Added { rooms, .. } = did else {
        panic!("{did:?}")
    };
    assert_eq!(rooms, 26_720);
    assert_eq!(pack.schema_version(), 2);
    assert!(pack.has_places());
    assert!(pack.meta("places_added_by").unwrap().is_some());
    drop(pack);
    for t in PLACE_TABLES {
        let (want_sql, want) = dump(common::pack_path(), t);
        let (sql, got) = dump(&path, t);
        assert_eq!(sql, want_sql, "{t}");
        assert!(!got.is_empty(), "{t}");
        assert!(got == want, "{t}: the rows differ from a fresh import's");
    }
    assert!(!dir.path().join("old.sqlite-journal").exists());

    // Once upgraded, a second load changes nothing.
    let before = std::fs::read(&path).unwrap();
    let (_, did) = WorldPack::ensure_places(&path).unwrap();
    assert_eq!(did, PlacesUpgrade::Present);
    assert!(std::fs::read(&path).unwrap() == before);
}

// Copies the shared pack (80 MB) and places its 26,720 rooms: about half a second in a debug
// build.
#[test]
fn a_read_only_old_pack_gets_its_places_in_memory_and_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = old_copy(dir.path());
    let mut perm = std::fs::metadata(&path).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&path, perm).unwrap();
    let before = std::fs::read(&path).unwrap();

    let (pack, did) = WorldPack::ensure_places(&path).unwrap();
    let PlacesUpgrade::InMemory { rooms, reason, .. } = did else {
        panic!("{did:?}")
    };
    assert_eq!(rooms, 26_720);
    assert!(reason.contains("read only"), "{reason}");
    assert_eq!(pack.schema_version(), 1);
    assert!(pack.has_places());
    let fresh = WorldPack::open(common::pack_path()).unwrap();
    assert_eq!(pack.places().unwrap(), fresh.places().unwrap());
    assert_eq!(pack.sheets().unwrap(), fresh.sheets().unwrap());
    assert_eq!(pack.areas().unwrap(), fresh.areas().unwrap());
    assert_eq!(pack.exit_misfits().unwrap(), fresh.exit_misfits().unwrap());
    drop(pack);
    assert!(
        std::fs::read(&path).unwrap() == before,
        "the file is unchanged"
    );
    assert!(!WorldPack::open(&path).unwrap().has_places());
}

#[test]
fn a_pack_with_places_is_not_touched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new.sqlite");
    std::fs::copy(common::pack_path(), &path).unwrap();
    let before = std::fs::read(&path).unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();

    let (pack, did) = WorldPack::ensure_places(&path).unwrap();
    assert_eq!(did, PlacesUpgrade::Present);
    assert_eq!(pack.schema_version(), 2);
    assert!(pack.meta("places_added_by").unwrap().is_none());
    drop(pack);
    assert!(std::fs::read(&path).unwrap() == before);
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        modified
    );
}
