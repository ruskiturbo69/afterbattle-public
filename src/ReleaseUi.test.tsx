import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { AppErrorBoundary } from "./ReleaseUi";

vi.mock("./api",()=>({api:{diagnostics:vi.fn()}}));

function Broken():never{throw new Error("C:\\private\\stack")}

describe("private alpha error boundary",()=>{
  it("renders a safe Polish fallback without a raw stack",()=>{
    localStorage.setItem("afterbattle-language","pl");
    const error=vi.spyOn(console,"error").mockImplementation(()=>{});
    render(<AppErrorBoundary><Broken/></AppErrorBoundary>);
    expect(screen.getByRole("heading",{name:"Afterbattle nie mogło załadować interfejsu"})).toBeInTheDocument();
    expect(screen.queryByText(/private|stack/)).not.toBeInTheDocument();
    error.mockRestore();
  });
});
