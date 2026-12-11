"""Makes the two files of the simulation stand (docs/semesters.md, «Симуляція»).
Subjects, teachers and the group are made up. Run: python3 make.py"""
import datetime as dt, json

GROUP = {"id": 990001, "name": "ТС-01", "faculty": "Тестовий факультет"}
TIMES = ["08:30:00", "10:25:00", "12:20:00", "14:15:00", "16:10:00"]

def dates(first, weekday, step=14, n=8):
    # every class of a fortnight from the first date with this weekday
    d = first + dt.timedelta(days=(weekday - first.weekday()) % 7)
    return [(d + dt.timedelta(days=step * k)).isoformat() for k in range(n)]

def schedule(subjects, first):
    weeks = [[{"day": day, "pairs": []} for day in ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб"]] for _ in range(2)]
    for n, (name, teacher, kinds) in enumerate(subjects):
        for k, tag in enumerate(kinds):
            week, day, slot = k % 2, n % 5, (n + k + 2 * (n // 5)) % len(TIMES)
            first_of_week = first + dt.timedelta(days=7 * week)
            weeks[week][day]["pairs"].append({
                "teacherName": teacher, "lecturer": {"id": f"t{n}", "name": teacher},
                "type": {"lec": "Лек", "prac": "Прак", "lab": "Лаб"}[tag] + " на кафедрі", "tag": tag,
                "time": TIMES[slot], "name": name, "place": "", "location": f"{100 + n}-{k + 1}",
                "dates": dates(first_of_week, day),
            })
    return {"groupCode": GROUP["name"], "scheduleFirstWeek": weeks[0], "scheduleSecondWeek": weeks[1]}

def exams(entries):
    out = []
    for i, (subject, kind, when, teacher) in enumerate(entries):
        out.append({"id": f"sim-{i}", "date": when, "subject": subject, "subjectShort": None,
                    "lecturerName": teacher, "lecturer": {"id": f"e{i}", "name": teacher},
                    "room": f"{200 + i}-18", "group": GROUP["name"], "groupId": GROUP["id"], "type": kind})
    return out

# winter session of the 1st semester; the API keeps it after the new schedule appears
SESSION = exams([
    ("Математичний аналіз (консультація)", None, "2027-01-08T10:25:00", "Сидоренко Олена Петрівна"),
    ("Математичний аналіз (екзамен)", "Exam", "2027-01-09T08:30:00", "Сидоренко Олена Петрівна"),
    ("Основи програмування (екзамен)", "Exam", "2027-01-14T10:25:00", "Мельничук Тарас Ігорович"),
    ("Хімія (залік)", "Assessment", "2026-12-24T12:20:00", "Гордієнко Віра Степанівна"),
    ("Історія України (залік)", "Assessment", "2026-12-23T10:25:00", "Ткачук Остап Романович"),
    ("Фізика (екзамен)", "Exam", "2027-01-18T08:30:00", "Лисенко Ярослав Андрійович"),
    ("Іноземна мова (залік)", "Assessment", "2026-12-22T14:15:00", "Коваль Ірина Миколаївна"),
])

AUTUMN = [
    ("Математичний аналіз", "Сидоренко Олена Петрівна", ["lec", "prac"]),
    ("Фізика", "Лисенко Ярослав Андрійович", ["lec", "lab"]),
    ("Хімія", "Гордієнко Віра Степанівна", ["lec", "lab"]),
    ("Основи програмування", "Мельничук Тарас Ігорович", ["lec", "lab"]),
    ("Іноземна мова", "Коваль Ірина Миколаївна", ["prac", "prac"]),
    ("Історія України", "Ткачук Остап Романович", ["lec", "prac"]),
]
SPRING = [
    ("Математичний аналіз", "Сидоренко Олена Петрівна", ["lec", "prac"]),
    ("Фізика", "Лисенко Ярослав Андрійович", ["lec", "lab"]),
    ("Алгоритми та структури даних", "Бойко Назар Олегович", ["lec", "lab"]),
    ("Дискретна математика", "Шевчишин Марта Ігорівна", ["lec", "prac"]),
    ("Іноземна мова", "Коваль Ірина Миколаївна", ["prac", "prac"]),
    ("Філософія", "Онищенко Богдан Васильович", ["lec", "prac"]),
]

def write(path, subjects, first):
    data = {"groups": [GROUP], "currentWeek": 1, "lessons": schedule(subjects, first), "exams": SESSION}
    with open(path, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=1)
        f.write("\n")

write("semester-1.json", AUTUMN, dt.date(2026, 9, 1))
write("semester-2.json", SPRING, dt.date(2027, 2, 1))
