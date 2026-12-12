-- Hunting log progress, kept apart from current_world so existing databases get it too.
CREATE TABLE `hunting_log`(
	`content_id` BIGINT NOT NULL PRIMARY KEY,
	`data` TEXT NOT NULL DEFAULT '{}'
);
