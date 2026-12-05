import "@testing-library/jest-dom/vitest";
import { cleanup, configure } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(cleanup);
// findBy*/waitFor give up after 1 s by default; with the CPU busy (agents compiling Rust) one render chain can take longer.
// Only the time to report a real failure grows; passing tests are as fast as before.
configure({ asyncUtilTimeout: 5000 });

// jsdom has no <dialog> modal API; emulate just the open attribute + close event.
if (typeof HTMLDialogElement !== "undefined" && !HTMLDialogElement.prototype.showModal) {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute("open");
    this.dispatchEvent(new Event("close"));
  };
}
