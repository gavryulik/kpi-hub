import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it, vi } from "vitest";
import Sidebar from "@/components/Sidebar";
import { TooltipProvider } from "@/components/ui/tooltip";
import About from "./About";

// every contact left empty, whatever the real config says
vi.mock("@/config/feedback", () => ({
  FEEDBACK_FORM_URL: "", FEEDBACK_TELEGRAM_URL: "", FEEDBACK_EMAIL: "", REPO_URL: "", ISSUES_URL: "",
}));

const render = (node: React.ReactNode) =>
  renderToStaticMarkup(<MemoryRouter><TooltipProvider>{node}</TooltipProvider></MemoryRouter>);

describe("«Про застосунок»", () => {
  it("has its item in the side menu, next to «Налаштування»", () => {
    const html = render(<Sidebar />);
    expect(html).toContain('href="/about"');
    expect(html.indexOf('href="/about"')).toBeGreaterThan(html.indexOf('href="/settings"'));
    expect(html).toContain("Про застосунок");
  });

  it("hides the contact buttons while the contacts are empty", () => {
    const html = render(<About />);
    expect(html).toContain("Неофіційний застосунок для студентів КПІ");
    expect(html).toContain("Скоро тут");
    for (const button of ["Повідомити про помилку", "Запропонувати покращення", "Репозиторій", "діагностику"]) {
      expect(html).not.toContain(button);
    }
  });

  it("offers the jar behind one «Підтримати» button, with nothing to copy", () => {
    const html = render(<About />);
    expect(html).toContain("Застосунок безкоштовний. Якщо він тобі допомагає, можеш підтримати автора.");
    expect(html).toMatch(/Підтримати<\/button>/);
    expect(html).not.toContain("Скопіювати");
    expect(html).not.toMatch(/\d{4} \d{4}/);
  });

  it("shows the name and the note, without the version line", () => {
    const html = render(<About />);
    expect(html).toContain("КПІ Хаб");
    expect(html).not.toContain("Версія");
  });
});
