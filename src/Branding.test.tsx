import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import brandSvg from "./assets/afterbattle-mark.svg?raw";
import { BrandMark, EmptyState, SidebarNavItem, TrendDelta } from "./Ui";

describe("Alpha 0.2 branding and accessibility", () => {
  it("uses the local SVG brand mark without an external resource", () => {
    const view = render(<BrandMark decorative={false}/>);
    const image = screen.getByRole("img", { name: "Afterbattle" });
    expect(image.getAttribute("src")).toMatch(/afterbattle-mark|data:image\/svg\+xml/);
    expect(image.getAttribute("src")).not.toMatch(/^https?:/);
    expect(brandSvg).not.toMatch(/(?:href|src)=["']https?:\/\//);
    expect(view.container.querySelector(".brand-mark")).toBeInTheDocument();
  });

  it("gives trend direction textual meaning and empty states a heading", () => {
    render(<><TrendDelta direction="up" value={12} language="en"/><EmptyState title="No trend data"/></>);
    expect(screen.getByText(/Increase/)).toHaveClass("trend-up");
    expect(screen.getByText("No trend data").tagName).toBe("STRONG");
  });

  it("keeps native keyboard focus and does not load an external font stylesheet", () => {
    render(<button type="button">Keyboard action</button>);
    expect(screen.getByRole("button", { name: "Keyboard action" })).toHaveProperty("tabIndex", 0);
    expect(document.querySelector('link[href*="fonts.googleapis"]')).toBeNull();
  });

  it("uses a larger framed sidebar mark and icon navigation without template numbering", () => {
    const view = render(<><BrandMark variant="sidebar"/><nav><SidebarNavItem active icon="home" label="Start" onClick={() => undefined}/><SidebarNavItem active={false} icon="goal" label="Goals" onClick={() => undefined}/></nav></>);
    expect(view.container.querySelector(".brand-mark-sidebar")).toBeInTheDocument();
    expect(view.container.querySelectorAll("nav .ui-icon")).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Start" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("button", { name: "Start" })).toHaveClass("nav-item-active");
    expect(screen.getByRole("button", { name: "Goals" })).toHaveClass("nav-item-idle");
    expect(screen.getByRole("button", { name: "Goals" })).not.toHaveClass("active");
    expect(view.container.textContent).not.toMatch(/\b0[1-6]\b/);
  });
});
