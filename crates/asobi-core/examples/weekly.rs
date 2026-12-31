//! Makes a library whose chapters came once a week (tools/prepare-script.sh): `weekly library.db`. The newest of each manga came one to
//! six days ago, on another day for each. The last manga is completed.

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let db = asobi_db::connect(&path, asobi_db::vfs::NAME).unwrap();
    let day = 24 * 3600 * 1000;
    db.execute("UPDATE manga SET user_favorite_at = coalesce(user_favorite_at, 1), remote_status = 1 WHERE state_chapters > 0", []).unwrap();
    db.execute("UPDATE chapter SET remote_date_upload = ?1 - ?2 * (1 + manga_id % 6 + 7 * remote_order)", [asobi_db::now_ms(), day]).unwrap();
    db.execute("UPDATE manga SET remote_status = 2 WHERE id = (SELECT max(id) FROM manga WHERE state_chapters > 0)", []).unwrap();
}
