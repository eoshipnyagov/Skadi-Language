"""Interactive Skadi TUI design mock. Python standard library; no project I/O.

Run: python skadi_mock.py
Check every demo screen: python skadi_mock.py --self-check
"""

from __future__ import annotations

import sys
import tkinter as tk
import tkinter.font as tkfont
from dataclasses import dataclass


@dataclass(frozen=True)
class Action:
    name: str
    key: str
    detail: str
    cli: str
    target: str


ACTIONS = [
    Action("Проверить код", "c", "Проверяет синтаксис и типы. C-компилятор не нужен. Файлы не меняются.", "skadi check", "check"),
    Action("Собрать программу", "b", "Skadi → C → исполняемый файл. Требуется C-компилятор выбранной платформы.", "skadi build", "build"),
    Action("Запустить программу", "r", "Собирает проект и запускает программу. Результат появится на экране «Вывод».", "skadi run", "run"),
    Action("Проверить окружение", "d", "Ищет C-компилятор и показывает, что нужно настроить для сборки.", "skadi doctor", "environment"),
    Action("Создать проект", "n", "Создаёт папку с Skadi.toml и стартовым main.skd. В макете меняет только экран.", "skadi new hello", "new"),
    Action("Открыть проект", "o", "Выбирает папку с Skadi.toml. В макете путь демонстрационный и не читается.", "cd <project>; skadi tui", "open"),
    Action("Разобрать диагностику", "e", "Показывает место ошибки, объяснение и возможное исправление.", "skadi check", "diagnostics"),
    Action("Изучить Skadi", "g", "Короткая прогулка: исходник → проверка → запуск → объяснение результата.", "skadi quick-run main.skd", "learn"),
    Action("Исходный код", "s", "Просмотр демонстрационного main.skd. Для редактирования используется внешний редактор.", "Открыть main.skd в редакторе", "source"),
    Action("Жизненный цикл", "l", "Объясняет последовательность создания, использования и завершения ресурсов.", "skadi analyze", "lifecycle"),
    Action("Отладка программы", "x", "Исходная позиция, стек вызовов и значения переменных в одном рабочем пространстве.", "skadi debug", "debug"),
    Action("Настройки проекта", "m", "Показывает manifest и настройки сборки. Здесь переключается только demo-target.", "Skadi.toml / skadi build --target <target>", "config"),
    Action("Справка по клавишам", "?", "Действия доступны по клавишам и кликом. Esc закрывает диалог или возвращает домой.", "skadi tui --help", "help"),
]

SCREENS = [
    ("home", "Главная", "p"), ("source", "Исходник", "s"),
    ("diagnostics", "Диагностика", "e"), ("output", "Вывод", "v"),
    ("lifecycle", "Жизненный цикл", "l"), ("debug", "Отладка", "x"), ("environment", "Окружение", "d"),
    ("config", "Настройки", "m"), ("learn", "Изучить Skadi", "g"),
    ("help", "Справка", "?"),
]
SCENARIOS = [
    ("empty", "Первый запуск", "Нет проекта. Интерфейс помогает создать или открыть его."),
    ("ready", "Проект открыт", "Есть исходник, но проверка и запуск ещё не выполнялись."),
    ("checked", "Проверка прошла", "Пора собрать и запустить первую программу."),
    ("error", "Ошибка в коде", "Объяснение ошибки с исходником и возможным исправлением."),
    ("missing", "Нет C-компилятора", "Проверка кода доступна; сборке нужна настройка окружения."),
    ("ran", "Успешный запуск", "Показаны результат программы и дальнейшие возможности."),
]
THEMES = {
    "dark": dict(bg="#101820", panel="#16222e", ink="#e5edf5", muted="#a6bacb", border="#486074", accent="#6ddad4", good="#9cddb0", warn="#f2cc8f", bad="#ff9aab", select="#243b4b"),
    "light": dict(bg="#f4f6f8", panel="#ffffff", ink="#182d40", muted="#52677b", border="#92a4b3", accent="#006e70", good="#22613d", warn="#80520c", bad="#ab2345", select="#dceef0"),
    "mono": dict(bg="#101010", panel="#171717", ink="#f5f5f5", muted="#c0c0c0", border="#808080", accent="#ffffff", good="#ffffff", warn="#ffffff", bad="#ffffff", select="#353535"),
}


class Mock:
    def __init__(self, root: tk.Tk):
        self.root = root
        root.title("Skadi — интерактивный макет TUI")
        root.geometry("1230x840")
        root.minsize(760, 600)
        self.font = tkfont.Font(family="Consolas", size=12)
        self.bold = tkfont.Font(family="Consolas", size=12, weight="bold")
        self.cw = self.font.measure("M")
        self.ch = self.font.metrics("linespace") + 3
        self.canvas = tk.Canvas(root, highlightthickness=0, takefocus=True)
        self.canvas.pack(fill="both", expand=True)
        self.theme = "dark"
        self.screen = "home"
        self.scenario = "empty"
        self.name = "hello"
        self.path = "~/projects/hello"
        self.target = "host (auto)"
        self.status = "Выберите первый шаг. Все данные демонстрационные."
        self.dialog: str | None = None
        self.query = ""
        self.selected = 0
        self.lesson = 0
        self.diag = 0
        self.scroll = 0
        self.busy: str | None = None
        self.job = 0
        self.hits: list[tuple[tuple[float, float, float, float], object]] = []
        self.cols, self.rows = 110, 37
        self.content_bottom = None
        self.canvas.bind("<Configure>", lambda event: self.draw())
        self.canvas.bind("<Button-1>", self.click)
        self.canvas.bind("<MouseWheel>", self.wheel)
        self.canvas.bind("<Motion>", self.hover)
        root.bind("<KeyPress>", self.key)
        self.canvas.focus_set()

    @property
    def colors(self):
        return THEMES[self.theme]

    def text(self, x, y, value, color="ink", bold=False, width=None):
        if self.content_bottom is not None and y >= self.content_bottom:
            return None
        if width is not None and len(value) > width:
            value = value[:max(0, width - 1)] + "…"
        return self.canvas.create_text(14 + x * self.cw, 12 + y * self.ch,
            anchor="nw", text=value, fill=self.colors[color], font=self.bold if bold else self.font)

    def lines(self, x, y, lines, width, color="ink"):
        """Wrap at character cells, preserving empty paragraphs."""
        import textwrap
        for line in lines:
            for part in textwrap.wrap(line, max(1, width), break_long_words=True) or [""]:
                self.text(x, y, part, color)
                y += 1
        return y

    def box(self, x, y, width, height, title, accent=False):
        c = self.colors
        self.canvas.create_rectangle(14 + x * self.cw, 12 + y * self.ch,
            14 + (x + width) * self.cw, 12 + (y + height) * self.ch,
            fill=c["panel"], outline=c["accent" if accent else "border"])
        self.text(x + 2, y, f" {title} ", "accent" if accent else "muted", bold=accent, width=width - 4)

    def button(self, x, y, label, callback, width=None, selected=False):
        if self.content_bottom is not None and y >= self.content_bottom:
            return
        w = width or len(label) + 2
        rect = (14 + x * self.cw, 12 + y * self.ch, 14 + (x + w) * self.cw, 12 + (y + 1) * self.ch)
        self.canvas.create_rectangle(*rect, fill=self.colors["select" if selected else "panel"], outline="")
        self.text(x + 1, y, label, "accent", bold=selected, width=w - 2)
        self.hits.append((rect, callback))

    def navigate(self, screen):
        self.screen, self.scroll = screen, 0
        self.draw()

    def next_action(self):
        return {
            "empty": ("Создайте первый проект", "Стартовый шаблон даст вам manifest и main.skd. Или откройте существующий проект.", "new", "n"),
            "ready": ("Проверьте исходный код", "Начните с синтаксиса и типов. Проверка работает даже без установленного C-компилятора.", "check", "c"),
            "checked": ("Запустите первую программу", "Код прошёл проверку. Запуск соберёт программу и покажет её вывод.", "run", "r"),
            "error": ("Разберите ошибку в исходнике", "У переменной нет объявления. Посмотрите строку, объяснение и вариант исправления.", "diagnostics", "e"),
            "missing": ("Настройте C-компилятор", "Код можно проверять уже сейчас. Для сборки и запуска нужен компилятор платформы.", "environment", "d"),
            "ran": ("Разберитесь, как это работает", "Программа вывела Hello, Skadi! Сравните исходник и результат в коротком уроке.", "learn", "g"),
        }[self.scenario]

    def draw(self):
        self.canvas.delete("all")
        self.hits = []
        self.content_bottom = None
        self.canvas.configure(bg=self.colors["bg"])
        self.cols = max(60, int((self.canvas.winfo_width() - 28) / self.cw))
        self.rows = max(25, int((self.canvas.winfo_height() - 24) / self.ch))
        self.text(0, 0, "SKADI", "accent", True)
        self.text(8, 0, "рабочее пространство", "muted")
        self.button(self.cols - 26, 0, ": Действия", lambda: self.open_dialog("palette"), 13)
        self.button(self.cols - 12, 0, "? Справка", lambda: self.navigate("help"), 12)
        project = "проект не открыт" if self.scenario == "empty" else f"{self.name} / main.skd / {self.target}"
        self.text(0, 2, project, "muted", width=self.cols - 2)
        x = 0
        if self.cols >= 90:
            self.box(0, 4, 22, self.rows - 9, "Разделы")
            for i, (screen, label, key) in enumerate(SCREENS):
                self.button(1, 6 + i * 2, f"{key} {label}", lambda s=screen: self.navigate(s), 20, screen == self.screen)
            self.text(2, self.rows - 9, "F2 сценарий", "muted")
            x = 24
        w, y, h = self.cols - x, 4, self.rows - 9
        self.content_bottom = y + h - 1
        getattr(self, "draw_" + self.screen)(x, y, w, h)
        self.content_bottom = None
        # Always reserve the footer; content never pushes help off the screen.
        self.text(0, self.rows - 4, "МАКЕТ · команды не выполняются · файлы не читаются и не меняются", "warn", width=self.cols)
        hints = "Enter следующий шаг  : действия  ? помощь  F2 сценарий  F4 тема  q выход"
        if self.screen == "diagnostics":
            hints = "↑/↓ выбрать сообщение  c повторить проверку  Esc главная  : действия  ? помощь"
        elif self.screen == "learn":
            hints = "←/→ шаг урока  Enter попробовать  Esc главная  : действия  F2 сценарий"
        elif self.screen == "config":
            hints = "t сменить demo-target  Esc главная  : действия  F4 тема  q выход"
        elif self.screen != "home":
            hints = "Esc главная  Tab следующий раздел  : действия  ? помощь  F2 сценарий  q выход"
        if self.busy:
            hints = "Демонстрационная операция… Esc отменить"
        self.text(0, self.rows - 3, hints, "accent", width=self.cols)
        self.text(0, self.rows - 2, self.status, "muted", width=self.cols)
        if self.dialog:
            self.draw_dialog()

    def draw_home(self, x, y, w, h):
        title, why, action, key = self.next_action()
        self.box(x, y, w, 8, "Следующий шаг", True)
        self.text(x + 2, y + 2, title, "ink", True)
        self.lines(x + 2, y + 3, [why], w - 4, "muted")
        self.button(x + 2, y + 5, f"[Enter / {key}] {title}", lambda: self.dispatch(action), min(w - 4, 52), True)
        self.button(x + 2, y + 6, "[o] Открыть проект", lambda: self.dispatch("open"), 24)
        self.button(x + 28, y + 6, "[:] Все действия", lambda: self.open_dialog("palette"), 23)
        y, h = y + 9, h - 9
        left = max(28, (w - 2) // 2)
        right = w - left - 2
        self.box(x, y, left, h, "Первые пять минут")
        steps = [("1. Создать проект", "new"), ("2. Посмотреть main.skd", "source"), ("3. Проверить код", "check"), ("4. Проверить окружение", "environment"), ("5. Запустить программу", "run")]
        for i, (label, a) in enumerate(steps):
            self.button(x + 1, y + 2 + i * (2 if h >= 14 else 1), label, lambda a=a: self.dispatch(a), left - 2)
        if h >= 15:
            self.lines(x + 2, y + 13, ["Те же команды доступны в CLI.", "Подсказки — в палитре действий."], left - 4, "muted")
        rx = x + left + 2
        self.box(rx, y, right, h, "Состояние проекта")
        if self.scenario == "empty":
            content = ["Проект ещё не открыт.", "", "Skadi.toml — настройки проекта.", "main.skd — ваша программа.", "build/ — результат сборки.", "", "Ничего помнить наизусть не нужно: откройте : и найдите действие."]
        else:
            content = [f"Папка: {self.path}", f"Проверка: {'ошибка' if self.scenario == 'error' else 'пройдена (demo)' if self.scenario in ('checked', 'ran') else 'не запускалась'}",
                f"Компилятор: {'не найден' if self.scenario == 'missing' else 'не проверен' if self.scenario == 'ready' else 'demo clang'}", "",
                "Последний результат:", "Hello, Skadi!" if self.scenario == "ran" else "Проверка: undefined name" if self.scenario == "error" else "Нет вывода программы.", "", "[g] Урок с объяснениями", "[F2] Попробовать другой сценарий"]
        self.lines(rx + 2, y + 2, content[:max(1, h - 3)], right - 4)

    def draw_source(self, x, y, w, h):
        self.box(x, y, w, h, "main.skd · демонстрационный исходник")
        self.text(x + 2, y + 2, " 1  output(\"Hello, Skadi!\")", "accent")
        if self.scenario == "error":
            self.text(x + 2, y + 3, " 2  output(message)", "bad")
            self.text(x + 2, y + 4, "          ^ имя не объявлено", "bad")
        self.lines(x + 2, y + 7, ["Что здесь происходит", "", "output выводит текст в консоль.", "Строка в кавычках — текстовое значение.", "", "Изменять код удобно во внешнем редакторе.", "TUI помогает проверить, запустить и понять результат."], w - 4)
        self.button(x + 2, y + h - 3, "[c] Проверить код", lambda: self.dispatch("check"), 25)

    def draw_diagnostics(self, x, y, w, h):
        self.box(x, y, w, h, "Диагностика · объяснение рядом с ошибкой")
        if self.scenario != "error":
            self.lines(x + 2, y + 2, ["Нет ошибок в демонстрационной проверке." if self.scenario in ("checked", "ran") else "Проверка ещё не выполнена.", "", "Здесь будут ошибки и предупреждения с исходной строкой.", "Для примера выберите F2 → Ошибка в коде."], w - 4)
            self.button(x + 2, y + 9, "[c] Проверить", lambda: self.dispatch("check"), 22)
            return
        self.button(x + 2, y + 2, "[ERROR] main.skd:2:8 · SC-SEM-020", lambda: self.select_diag(0), w - 4, self.diag == 0)
        self.button(x + 2, y + 4, "[INFO] Проверка остановлена перед сборкой", lambda: self.select_diag(1), w - 4, self.diag == 1)
        if self.diag == 0:
            self.lines(x + 2, y + 7, [" 2 | output(message)", "            ^^^^^^^", "", "Почему", "message используется, но не объявлена в этой области.", "", "Что попробовать", "Если нужен текст, возьмите его в кавычки:", '    output("message")', "", "Если нужна переменная, объявите её перед использованием.", "После изменения файла повторите check.", "", "Пример исправления в макете не сохраняет файлы."], w - 4)
            self.button(x + 2, y + h - 3, "Показать исправленный сценарий", lambda: self.set_scenario("ready"), min(40, w - 4))
        else:
            self.lines(x + 2, y + 7, ["Сборка не началась, потому что проверка нашла ошибку.", "", "Это ошибка исходника; установка C-компилятора её не исправит.", "Выберите сообщение ERROR, чтобы увидеть исходную строку."], w - 4)

    def draw_output(self, x, y, w, h):
        self.box(x, y, w, h, "Вывод · журнал демонстрационной операции")
        if self.busy:
            lines = ["[RUNNING] " + self.busy, "", "[1/3] Проверка исходника", "[2/3] Skadi → C", "[3/3] Сборка и запуск", "", "Можно отменить через Esc."]
        elif self.scenario == "ran":
            lines = ["$ skadi run", "", "[OK] Проверка исходника", "[OK] Сборка · host · demo clang", "", "stdout", "─────────────────────────────────", "Hello, Skadi!", "", "stderr: пусто", "Код завершения: 0", "", "Программа успешно завершилась.", "Следующий шаг: открыть исходник или пройти короткий урок."]
        else:
            lines = ["[OK] Сборка завершена (demo)." if self.status.startswith("[OK] Исполняемый") else "Вывода пока нет.", "", "[r] Собрать и запустить демонстрационную программу.", "[b] Только собрать: программа не будет запускаться.", "", "В настоящем TUI здесь полезны потоковый вывод и отмена."]
        self.lines(x + 2, y + 2, lines, w - 4)
        self.button(x + 2, y + h - 3, "[r] Запустить", lambda: self.dispatch("run"), 23)

    def draw_environment(self, x, y, w, h):
        self.box(x, y, w, h, "Окружение · что нужно для сборки")
        missing = self.scenario == "missing"
        self.text(x + 2, y + 2, "[MISSING] C-компилятор" if missing else "[DEMO OK] clang · host", "warn" if missing else "good", True)
        self.lines(x + 2, y + 5, ["Зачем это нужно", "Skadi переводит программу в C. Чтобы получить исполняемый файл, нужен внешний C-компилятор.", "", "Что уже доступно", "Проверка синтаксиса, типов и просмотр исходника.", "", "Что нужно настроить", "В реальном doctor здесь должна быть инструкция для вашей ОС и выбранного target.", "В макете установки нет — можно переключить сценарий.", "", "CLI: skadi doctor"], w - 4)
        self.button(x + 2, y + h - 3, "Компилятор настроен (demo)", lambda: self.set_scenario("checked"), min(w - 4, 35))

    def draw_lifecycle(self, x, y, w, h):
        self.box(x, y, w, h, "Жизненный цикл · учебный пример")
        self.lines(x + 2, y + 2, ["Task worker  [INFO]", "", "создана → выполняется → ожидание → завершена", "", "Почему это полезно", "Здесь можно увидеть, кто владеет задачей и где ожидается её завершение.", "", "Возможная проблема", "Ожидание без срока может блокировать выполнение.", "", "Следующее действие", "Проверьте путь завершения и обработку ошибки ожидания.", "", "Это иллюстрация формы интерфейса, а не анализ main.skd.", "В настоящем TUI факты должны вести к месту в исходнике.", "", "CLI: skadi analyze"], w - 4)

    def draw_config(self, x, y, w, h):
        self.box(x, y, w, h, "Настройки · данные макета")
        self.lines(x + 2, y + 2, ["Skadi.toml", "", "[package]", f'name = "{self.name}"', 'entry = "main.skd"', "", "Настройки сборки на время сеанса", f"target: {self.target}", "C compiler: auto", "", "Target — платформа, для которой собирается программа.", "Настройка сеанса не обязательно меняет manifest.", "", "Изменения здесь живут только до закрытия макета."], w - 4)
        self.button(x + 2, y + h - 3, "[t] Сменить demo-target", self.switch_target, 32)

    def draw_debug(self, x, y, w, h):
        self.box(x, y, w, h, "Отладка · пример остановленной программы")
        self.lines(x + 2, y + 2, ["[PAUSED · DEMO] worker.skd:8 · thread 17", "", " 8 | output(value)", "", "Стек вызовов", " > worker  · worker.skd:8", "   main    · main.skd:3", "", "Переменные", "   value: Int = 42", "", "Что дальше", "В настоящем отладчике F10 выполняет следующую инструкцию, F5 продолжает до следующей остановки.", "", "В макете показаны только расположение и пояснения.", "CLI: skadi debug"], w - 4)

    def draw_learn(self, x, y, w, h):
        lessons = [
            ("1 / 3 · Прочитайте исходник", ['output("Hello, Skadi!")', "", "Здесь одна инструкция: вывести строку.", "Кавычки отличают текст от имени переменной.", "", "Enter откроет исходник; → перейдёт к проверке."], "source"),
            ("2 / 3 · Проверьте программу", ["$ skadi check", "", "Проверка находит ошибки до сборки.", "C-компилятор для этого не требуется.", "", "Enter покажет demo-проверку; → перейдёт к запуску."], "check"),
            ("3 / 3 · Запустите и сравните", ["$ skadi run", "", "Ожидаемый stdout:", "Hello, Skadi!", "", "run включает сборку. Здесь уже нужен C-компилятор.", "Enter покажет demo-запуск.", "", "Попробуйте F2 → Ошибка в коде, чтобы увидеть диагностику."], "run"),
        ]
        title, lines, action = lessons[self.lesson]
        self.box(x, y, w, h, "Изучить Skadi · короткий маршрут", True)
        self.text(x + 2, y + 2, title, "accent", True)
        self.lines(x + 2, y + 5, lines, w - 4)
        self.button(x + 2, y + h - 3, "← Назад", lambda: self.lesson_step(-1), 14)
        self.button(x + 18, y + h - 3, "Enter Попробовать", lambda: self.dispatch(action), 23, True)
        self.button(x + 43, y + h - 3, "Далее →", lambda: self.lesson_step(1), 14)

    def draw_help(self, x, y, w, h):
        self.box(x, y, w, h, "Справка · клавиатура и мышь")
        lines = ["Управление", "  : / Ctrl+P  найти действие с объяснением и CLI-командой", "  Enter       следующий шаг на главной / попробовать в уроке", "  Esc         закрыть диалог / отменить demo-операцию / домой", "  Tab         следующий раздел; Shift+Tab — предыдущий", "  q / Ctrl+C  закрыть макет", "", "Действия", "  n новый проект   o открыть   c проверить   b собрать", "  r запустить      d окружение   s исходник   e диагностика", "  g короткий урок  l lifecycle   m настройки   p главная", "", "Показать разные состояния", "  F2 сценарии: первый запуск, ошибка, нет компилятора, успех", "  F4 тема: тёмная / светлая / монохромная", "", "Все выделенные действия можно нажимать мышью.", "В поле поиска и имени проекта буквы вводят текст.", "Ничего не собирается, не устанавливается и не сохраняется.", "", "Идея названия", "  Пользовательская команда: skadi", "  Cargo-пакет может оставаться skadi-cli.", "  Имя в макете — предложение; реальный CLI не переименован."]
        visible = lines[self.scroll:self.scroll + max(1, h - 3)]
        for i, line in enumerate(visible):
            self.text(x + 2, y + 2 + i, line, "ink", width=w - 4)
        if len(lines) > h - 3:
            self.text(x + w - 18, y, " ↑/↓ прокрутка ", "muted")

    def open_dialog(self, kind):
        self.dialog, self.query, self.selected = kind, "", 0
        self.draw()

    def filtered(self):
        query = self.query.casefold()
        if self.dialog == "scenarios":
            return [s for s in SCENARIOS if query in " ".join(s).casefold()]
        return [a for a in ACTIONS if query in f"{a.name} {a.detail} {a.cli}".casefold()]

    def draw_dialog(self):
        # Discard underlying hit targets: dialogs own both mouse and keyboard.
        self.hits = []
        width = min(84, self.cols - 4)
        height = min(27, self.rows - 4)
        x, y = (self.cols - width) // 2, (self.rows - height) // 2
        titles = dict(palette="Палитра действий", scenarios="Выберите демонстрационный сценарий", new="Новый проект · demo", open="Открыть проект · demo")
        self.box(x, y, width, height, titles[self.dialog], True)
        if self.dialog in ("new", "open"):
            self.text(x + 2, y + 2, "Имя проекта:" if self.dialog == "new" else "Путь к проекту:")
            self.text(x + 2, y + 4, "> " + self.query + "_", "accent", width=width - 4)
            self.lines(x + 2, y + 7, ["Вводите текст с клавиатуры.", "Буквы c, r, q и другие здесь не запускают действия.", "", "Проект существует только в памяти макета.", "Папка не создаётся; указанный путь не читается."], width - 4, "muted")
            self.button(x + 2, y + height - 3, "Enter Подтвердить", self.confirm_dialog, 24, True)
        else:
            self.text(x + 2, y + 2, "Поиск: " + self.query + "_", "accent", width=width - 4)
            items = self.filtered()
            capacity = max(1, height - 13)
            start = max(0, self.selected - capacity + 1)
            for row, index in enumerate(range(start, min(len(items), start + capacity))):
                item = items[index]
                label = item[1] if self.dialog == "scenarios" else f"{item.name} [{item.key}]"
                self.button(x + 2, y + 4 + row, label, lambda index=index: self.choose(index), width - 4, index == self.selected)
            if items:
                item = items[self.selected]
                detail = [item[2]] if self.dialog == "scenarios" else [item.detail, "", "CLI: " + item.cli]
                self.lines(x + 2, y + height - 8, detail, width - 4)
            else:
                self.text(x + 2, y + 5, "Ничего не найдено. Измените запрос.", "warn")
            self.button(x + 2, y + height - 3, "Enter Выполнить", self.confirm_dialog, 24, True)
            self.text(x + 2, y + height - 2, "↑/↓ выбор · ввод фильтрует", "muted", width=width - 25)
        self.button(x + width - 21, y + height - 2, "Esc Закрыть", self.close_dialog, 19)

    def choose(self, index):
        self.selected = index
        self.draw()

    def confirm_dialog(self):
        if self.dialog in ("new", "open"):
            value = self.query.strip()
            if not value:
                self.status = "Введите имя или путь; данные останутся в макете."
                self.draw()
                return
            if self.dialog == "new":
                self.name, self.path = value, "~/projects/" + value
            else:
                self.path = value
                self.name = value.replace("\\", "/").rstrip("/").split("/")[-1] or "hello"
            self.dialog = None
            self.set_scenario("ready")
            return
        items = self.filtered()
        if not items:
            return
        item = items[self.selected]
        scenario_dialog = self.dialog == "scenarios"
        self.dialog = None
        if scenario_dialog:
            self.set_scenario(item[0])
        else:
            self.dispatch(item.target)

    def close_dialog(self):
        self.dialog = None
        self.draw()

    def set_scenario(self, scenario):
        self.job += 1
        self.busy = None
        self.scenario, self.screen, self.diag = scenario, "home", 0
        self.status = next(s[2] for s in SCENARIOS if s[0] == scenario)
        self.draw()

    def dispatch(self, action):
        if action in ("new", "open"):
            self.open_dialog(action)
        elif action in ("check", "build", "run"):
            if self.scenario == "empty":
                self.status = "Сначала создайте или откройте проект."
                self.screen = "home"
                self.draw()
            elif self.scenario == "error":
                self.status = "[ERROR] Проверка нашла ошибку в main.skd:2. Сборка не началась."
                self.navigate("diagnostics")
            elif self.scenario == "missing" and action != "check":
                self.status = "[MISSING] Сборка требует C-компилятор. Смотрите «Окружение»."
                self.navigate("environment")
            else:
                self.simulate(action)
        else:
            self.navigate(action)

    def simulate(self, action):
        self.job += 1
        job = self.job
        self.busy = {"check": "Проверка исходника", "build": "Сборка программы", "run": "Сборка и запуск"}[action]
        self.screen = "output"
        self.status = "Демонстрационная операция выполняется… Esc отменит её."
        self.draw()
        def finish():
            if job != self.job:
                return
            self.busy = None
            if action == "run":
                self.scenario, self.screen = "ran", "output"
                self.status = "[OK] Программа завершилась с кодом 0. Вывод — Hello, Skadi!"
            elif action == "check":
                if self.scenario != "missing":
                    self.scenario = "checked"
                self.screen = "home"
                self.status = "[OK] Ошибок нет (demo). Следующий шаг показан на главной."
            else:
                self.scenario, self.screen = "checked", "output"
                self.status = "[OK] Исполняемый файл собран (demo). Для запуска нажмите r."
            self.draw()
        self.root.after(1100, finish)

    def lesson_step(self, direction):
        self.lesson = max(0, min(2, self.lesson + direction))
        self.draw()

    def select_diag(self, index):
        self.diag = index
        self.draw()

    def switch_target(self):
        self.target = "x86_64-unknown-linux-gnu" if self.target == "host (auto)" else "host (auto)"
        self.status = "Изменён только demo-target. Manifest не записывается."
        self.draw()

    def click(self, event):
        self.canvas.focus_set()
        for (x1, y1, x2, y2), callback in reversed(self.hits):
            if x1 <= event.x <= x2 and y1 <= event.y <= y2:
                callback()
                break

    def wheel(self, event):
        if self.screen == "help" and not self.dialog:
            self.scroll = max(0, min(22, self.scroll + (-1 if event.delta > 0 else 1)))
            self.draw()

    def hover(self, event):
        hit = any(x1 <= event.x <= x2 and y1 <= event.y <= y2 for (x1, y1, x2, y2), _ in self.hits)
        self.canvas.configure(cursor="hand2" if hit else "")

    def key(self, event):
        key, char, ctrl = event.keysym, event.char, bool(event.state & 4)
        if ctrl and key.lower() == "c":
            self.root.destroy()
            return "break"
        if self.dialog:
            if key == "Escape":
                self.close_dialog()
            elif key == "Return":
                self.confirm_dialog()
            elif key == "BackSpace":
                self.query = self.query[:-1]
                self.selected = 0
                self.draw()
            elif key in ("Up", "Down") and self.dialog in ("palette", "scenarios"):
                self.selected = max(0, min(len(self.filtered()) - 1, self.selected + (1 if key == "Down" else -1)))
                self.draw()
            elif char and char.isprintable() and not ctrl:
                self.query += char
                self.selected = 0
                self.draw()
            return "break"
        if key == "Escape":
            if self.busy:
                self.job += 1
                self.busy = None
                self.status = "Demo-операция отменена. Можно повторить действие."
            self.navigate("home")
        elif key == "F2":
            self.open_dialog("scenarios")
        elif key == "F4":
            themes = list(THEMES)
            self.theme = themes[(themes.index(self.theme) + 1) % len(themes)]
            self.draw()
        elif char == ":" or (ctrl and key.lower() == "p"):
            self.open_dialog("palette")
        elif char == "q":
            self.root.destroy()
        elif self.busy:
            return "break"
        elif key in ("Tab", "ISO_Left_Tab"):
            index = next(i for i, s in enumerate(SCREENS) if s[0] == self.screen)
            delta = -1 if key == "ISO_Left_Tab" or event.state & 1 else 1
            self.navigate(SCREENS[(index + delta) % len(SCREENS)][0])
        elif key == "Return" and self.screen == "home":
            self.dispatch(self.next_action()[2])
        elif key == "Return" and self.screen == "learn":
            self.dispatch(["source", "check", "run"][self.lesson])
        elif self.screen == "learn" and key in ("Left", "Right"):
            self.lesson_step(1 if key == "Right" else -1)
        elif self.screen == "diagnostics" and key in ("Up", "Down"):
            self.select_diag(1 if key == "Down" else 0)
        elif self.screen == "help" and key in ("Up", "Down"):
            self.scroll = max(0, min(22, self.scroll + (1 if key == "Down" else -1)))
            self.draw()
        elif self.screen == "config" and char == "t":
            self.switch_target()
        elif char == "p":
            self.navigate("home")
        elif char == "v":
            self.navigate("output")
        else:
            action = next((a for a in ACTIONS if a.key == char), None)
            if action:
                self.dispatch(action.target)
        return "break"


def self_check(root, app):
    """Render all states at two sizes and check input routing and demo guards."""
    import types
    count = 0
    for geometry in ("1230x840", "780x660"):
        root.geometry(geometry)
        root.update()
        for theme in THEMES:
            app.theme = theme
            for scenario, _, _ in SCENARIOS:
                app.set_scenario(scenario)
                for screen, _, _ in SCREENS:
                    app.navigate(screen)
                    root.update_idletasks()
                    assert app.canvas.find_all()
                    count += 1
                for dialog in ("palette", "scenarios", "new", "open"):
                    app.open_dialog(dialog)
                    root.update_idletasks()
                    assert app.hits
                    app.close_dialog()
    app.set_scenario("empty")
    app.open_dialog("new")
    for char in "crq hello":
        app.key(types.SimpleNamespace(keysym=char, char=char, state=0))
    assert app.query == "crq hello" and app.scenario == "empty"
    app.confirm_dialog()
    assert app.name == "crq hello" and app.scenario == "ready"
    app.open_dialog("palette")
    app.query = "doctor"
    assert len(app.filtered()) == 1
    app.confirm_dialog()
    assert app.screen == "environment"
    app.set_scenario("missing")
    app.dispatch("run")
    assert app.screen == "environment" and app.busy is None
    app.set_scenario("error")
    app.dispatch("build")
    assert app.screen == "diagnostics" and app.busy is None
    app.set_scenario("ready")
    app.dispatch("run")
    app.key(types.SimpleNamespace(keysym="Escape", char="", state=0))
    assert app.busy is None and app.screen == "home"
    # Let the cancelled callback fire: it must not replace the current screen.
    root.after(1200, root.quit)
    root.mainloop()
    assert app.scenario == "ready"
    print(f"OK: {count} screen renders, modal input, search, guards, cancellation")
    root.destroy()


if __name__ == "__main__":
    root = tk.Tk()
    app = Mock(root)
    if "--self-check" in sys.argv:
        self_check(root, app)
    else:
        root.mainloop()
