-- Automatic subjects from the schedule: teacher roles and disciplines the user opted out of.

-- { "Прізвище Ім'я По батькові": ["lec", "prac", "lab"] }; `subjects.teachers` keeps the plain name list.
ALTER TABLE subjects ADD COLUMN teacher_roles TEXT NOT NULL DEFAULT '{}';

-- Disciplines that must not get an automatic subject (user deleted the subject or chose "no subject").
CREATE TABLE ignored_disciplines (
  discipline TEXT PRIMARY KEY
);
