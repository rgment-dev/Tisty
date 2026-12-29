use rusqlite::{Connection, params};

use super::Cache;

/// The header of a document as its file stood under that stamp.
pub struct Headed {
    pub id: String,
    pub stamp: String,
    pub said: String,
}

impl Cache {
    /// What the header of a document says, or nothing once its file is another than the one read.
    pub(crate) fn header(&self, id: &str, stamp: &str) -> Option<String> {
        self.db
            .prepare_cached("SELECT said FROM header WHERE id = ? AND stamp = ?")
            .ok()?
            .query_row([id, stamp], |row| row.get(0))
            .ok()
    }

    // Nothing is lost when this fails: the file is read again.
    pub(crate) fn note_headers(&self, read: &[Headed]) {
        if !read.is_empty() {
            let _ = noted(&self.db, read);
        }
    }
}

fn noted(db: &Connection, read: &[Headed]) -> rusqlite::Result<()> {
    let tx = db.unchecked_transaction()?;
    {
        let mut put = tx.prepare("INSERT OR REPLACE INTO header VALUES (?, ?, ?)")?;
        for one in read {
            put.execute(params![one.id, one.stamp, one.said])?;
        }
    }
    tx.commit()
}
