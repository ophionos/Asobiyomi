//! Makes a library as if it had not been updated for a while (tools/prepare-script.sh): `fall-behind library.db 2` keeps every manga
//! whose chapters are known, and takes the newest two chapters of each away.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let count: i64 = args[2].parse().unwrap();
    let db = asobi_db::connect(&args[1], asobi_db::vfs::NAME).unwrap();
    db.execute("UPDATE manga SET user_favorite_at = coalesce(user_favorite_at, 1) WHERE state_chapters > 0", []).unwrap();
    db.execute("DELETE FROM chapter WHERE remote_order < ?1", [count]).unwrap();
}
