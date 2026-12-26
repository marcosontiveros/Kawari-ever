mod character;
mod friends;
mod linkshell;
mod mail;

mod housing;
mod models;

pub use models::{
    AetherCurrent, Aetheryte, Buddy, Character, ClassJob, Companion, Content, Customize, Friends,
    GrandCompany, House, HuntingLog, Mentor, Quest, SearchInfo, Unlock, Volatile,
};

mod schema;
mod social;

use diesel::{Connection, QueryDsl, RunQueryDsl, SqliteConnection, prelude::*};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use kawari::common::ObjectId;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

pub struct WorldDatabase {
    connection: SqliteConnection,
}

impl Default for WorldDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldDatabase {
    pub fn new() -> Self {
        let mut connection =
            SqliteConnection::establish("world.db").expect("Failed to open database!");

        connection.run_pending_migrations(MIGRATIONS).unwrap();
        Self::add_missing_columns(&mut connection);

        Self { connection }
    }

    /// The original project edits its only migration in place, so a database created
    /// before such a change never gets the new columns. Add them here if they're missing.
    fn add_missing_columns(connection: &mut SqliteConnection) {
        // (table, column, definition)
        const COLUMNS: &[(&str, &str, &str)] = &[
            ("volatile", "query", "TEXT NOT NULL DEFAULT '\"Public\"'"),
            // Added upstream on December 6, 2026 (house interiors)
            (
                "house_interior",
                "house_style",
                "INTEGER NOT NULL DEFAULT 0",
            ),
            // Added upstream on December 23, 2026 (friend estate teleports)
            ("house", "friend_teleportable", "BOOL NOT NULL DEFAULT 0"),
        ];

        #[derive(QueryableByName)]
        struct ColumnInfo {
            #[diesel(sql_type = diesel::sql_types::Text)]
            name: String,
        }

        for (table, column, definition) in COLUMNS {
            let existing: Vec<ColumnInfo> =
                diesel::sql_query(format!("PRAGMA table_info(`{table}`)"))
                    .load(connection)
                    .unwrap_or_default();
            // An empty list means the table doesn't exist (yet), so there's nothing to fix
            if existing.is_empty() || existing.iter().any(|x| x.name == *column) {
                continue;
            }

            tracing::info!("Adding missing column {column} to table {table} in the database");
            diesel::sql_query(format!(
                "ALTER TABLE `{table}` ADD COLUMN `{column}` {definition}"
            ))
            .execute(connection)
            .expect("Failed to add a missing column to the database!");
        }
    }

    fn generate_content_id() -> u32 {
        fastrand::u32(..)
    }

    fn generate_actor_id() -> ObjectId {
        ObjectId(fastrand::u32(..))
    }

    /// returns
    pub fn find_service_account(&mut self, for_content_id: u64) -> u64 {
        use schema::character::dsl::*;

        character
            .filter(content_id.eq(for_content_id as i64))
            .select(service_account_id)
            .first::<i64>(&mut self.connection)
            .unwrap_or_default() as u64
    }

    pub fn do_cleanup_tasks(&mut self) {
        // Ensure the most volatile aspects of the db are reset to a clean state.
        // We expect these to be "offline" as the initial state elsewhere for things like the online player count and friend lists to function correctly.
        {
            use schema::volatile::dsl::*;

            diesel::update(volatile)
                .set(is_online.eq(false))
                .execute(&mut self.connection)
                .unwrap();
        }

        // Clean up orphaned linkshells with no members that were missed somehow. This should theoretically not happen without manual database edits.
        {
            use schema::linkshell_members::dsl::*;

            for (orphaned_linkshell_id, _) in self.find_all_linkshells() {
                if let Ok(members) = linkshell_members
                    .select(models::LinkshellMembers::as_select())
                    .filter(linkshell_id.eq(orphaned_linkshell_id as i64))
                    .load(&mut self.connection)
                    && members.is_empty()
                {
                    tracing::info!(
                        "Found orphaned linkshell {orphaned_linkshell_id} with zero members, cleaning it up now."
                    );
                    self.remove_linkshell(orphaned_linkshell_id);
                }
            }

            // TODO: Auto-promote new owners in linkshells that don't have owners, which should theoretically not happen without manual database edits.
        }
    }
}

#[declare_sql_function]
extern "SQL" {
    fn datetime() -> diesel::sql_types::Text;
}

#[declare_sql_function]
extern "SQL" {
    fn unixepoch() -> diesel::sql_types::BigInt;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_missing_columns_to_old_databases() {
        let mut connection = SqliteConnection::establish(":memory:").unwrap();
        diesel::sql_query("CREATE TABLE `volatile`(`content_id` BIGINT NOT NULL PRIMARY KEY)")
            .execute(&mut connection)
            .unwrap();
        diesel::sql_query("INSERT INTO `volatile` VALUES (1)")
            .execute(&mut connection)
            .unwrap();

        WorldDatabase::add_missing_columns(&mut connection);
        // Running it again must not try to add the column twice
        WorldDatabase::add_missing_columns(&mut connection);

        #[derive(QueryableByName)]
        struct Row {
            #[diesel(sql_type = diesel::sql_types::Text)]
            query: String,
        }
        let rows: Vec<Row> = diesel::sql_query("SELECT `query` FROM `volatile`")
            .load(&mut connection)
            .unwrap();
        assert_eq!(rows[0].query, "\"Public\"");
    }
}

#[cfg(test)]
mod hunting_log_tests {
    use super::*;

    #[test]
    fn hunting_log_table_is_created_and_saved() {
        let mut connection = SqliteConnection::establish(":memory:").unwrap();
        connection.run_pending_migrations(MIGRATIONS).unwrap();

        let row = HuntingLog {
            content_id: 1,
            data: "{\"logs\":{}}".to_string(),
        };
        // Saved with replace_into, like character.rs, also when there's no row yet
        for _ in 0..2 {
            diesel::replace_into(schema::hunting_log::table)
                .values(&row)
                .execute(&mut connection)
                .unwrap();
        }
        let count: i64 = schema::hunting_log::table
            .count()
            .get_result(&mut connection)
            .unwrap();
        assert_eq!(count, 1);
    }
}
