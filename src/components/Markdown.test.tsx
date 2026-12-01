import { render, screen } from "@testing-library/react";
import { test, expect } from "vitest";
import { Markdown } from "./Markdown";

test("renders markdown but strips scripts and event handlers", () => {
  const { container } = render(
    <Markdown content={'<img src=x onerror="alert(1)"><script>alert(1)</script>**hi** [x](javascript:alert(1))'} />,
  );
  expect(container.querySelector("script")).toBeNull();
  expect(container.querySelector("img")?.getAttribute("onerror")).toBeNull();
  expect(container.innerHTML).toContain("<strong>hi</strong>");
  expect(container.querySelector('a[href^="javascript:"]')).toBeNull();
});

test("adds a copy button to code blocks", () => {
  render(<Markdown content={"```js\nconst x = 1;\n```"} />);
  expect(screen.getByRole("button", { name: /copy code/i })).toBeInTheDocument();
});
