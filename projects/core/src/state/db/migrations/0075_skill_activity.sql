-- A reversible diff is large and short-lived. Keep only the name, event and
-- time for reporting, including changes made by older clients on this DB.
CREATE TABLE skill_activity (
    skill TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('created', 'updated', 'deleted', 'undone')),
    at_ms INTEGER NOT NULL
);
CREATE INDEX skill_activity_time ON skill_activity(at_ms);
INSERT INTO skill_activity SELECT skill, action, changed_at_ms FROM skill_changes;
INSERT INTO skill_activity SELECT skill, 'undone', undone_at_ms FROM skill_changes
    WHERE undone_at_ms IS NOT NULL;

CREATE TRIGGER skill_activity_save AFTER INSERT ON skill_changes
BEGIN
    INSERT INTO skill_activity VALUES (NEW.skill, NEW.action, NEW.changed_at_ms);
END;
CREATE TRIGGER skill_activity_undo AFTER UPDATE OF undone_at_ms ON skill_changes
WHEN OLD.undone_at_ms IS NULL AND NEW.undone_at_ms IS NOT NULL
BEGIN
    INSERT INTO skill_activity VALUES (NEW.skill, 'undone', NEW.undone_at_ms);
END;
