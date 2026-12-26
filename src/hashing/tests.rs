use super::*;
use crate::test_dir::TestDir;

const NANOS_PER_SECOND: i128 = 1_000_000_000;
const FAKE_DIGEST: &str = "fake567890123456789012345678901234567890123456789012345678901234";

fn identity(dir: &TestDir, file: &str) -> Identity {
    let path = dir.path().join(file);
    Identity::of(&path, &fs::metadata(&path).unwrap()).unwrap()
}

/// A hasher that remembers a wrong hash, which reveals whether the file was read.
fn hasher_with_fake(dir: &TestDir, file: &str) -> Hasher {
    let entry = Entry { identity: identity(dir, file), digest: FAKE_DIGEST.into() };
    dir.write(".anthill-tasks/hashes", &format!("{HEADER}\n{}\n", entry.to_line(file)));
    Hasher::with_cache(dir.path())
}

#[test]
fn uses_a_remembered_hash_only_for_the_same_version_of_the_file() {
    let dir = TestDir::new();
    dir.write("with space", "old");
    let hasher = hasher_with_fake(&dir, "with space");
    assert_eq!(hasher.hash_file("with space").unwrap(), FAKE_DIGEST);
    assert_ne!(Hasher::without_cache(dir.path()).hash_file("with space").unwrap(), FAKE_DIGEST);

    dir.write("with space", "longer");
    assert_ne!(hasher.hash_file("with space").unwrap(), FAKE_DIGEST);
}

#[test]
fn notices_a_replaced_file_with_the_same_size_and_modification_time() {
    let dir = TestDir::new();
    dir.write("a", "old");
    let modified = fs::metadata(dir.path().join("a")).unwrap().modified().unwrap();
    let hasher = hasher_with_fake(&dir, "a");
    dir.write("b", "new");
    fs::File::options().write(true).open(dir.path().join("b")).unwrap().set_modified(modified).unwrap();
    fs::rename(dir.path().join("b"), dir.path().join("a")).unwrap();
    assert_ne!(hasher.hash_file("a").unwrap(), FAKE_DIGEST);
}

#[test]
fn fresh_files_are_not_remembered() {
    let dir = TestDir::new();
    dir.write("a", "1");
    let hasher = Hasher::with_cache(dir.path());
    hasher.hash_file("a").unwrap();
    assert!(lock(hasher.cache.as_ref().unwrap()).entries.is_empty());
}

#[test]
fn only_old_enough_times_are_settled() {
    let dir = TestDir::new();
    dir.write("a", "1");
    let changed =
        Identity { modified_nanos: 0, changed_nanos: 100 * NANOS_PER_SECOND, ..identity(&dir, "a") };
    let modified = Identity { modified_nanos: 100 * NANOS_PER_SECOND, changed_nanos: 0, ..changed };
    for identity in [changed, modified] {
        assert!(!identity.is_settled(99 * NANOS_PER_SECOND));
        assert!(!identity.is_settled(103 * NANOS_PER_SECOND));
        assert!(identity.is_settled(103 * NANOS_PER_SECOND + 1));
    }
}

#[test]
fn damaged_caches_are_ignored() {
    let dir = TestDir::new();
    dir.write("a", "1");
    let digest = Hasher::without_cache(dir.path()).hash_file("a").unwrap();
    for text in
        ["", "other header\n", &format!("{HEADER}\nbroken line\n"), &format!("{HEADER}\n{FAKE_DIGEST} 1 2")]
    {
        dir.write(".anthill-tasks/hashes", text);
        assert_eq!(Hasher::with_cache(dir.path()).hash_file("a").unwrap(), digest, "{text:?}");
    }
}
