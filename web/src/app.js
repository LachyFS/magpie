// wasm-bindgen output from scripts/build_web.sh. Initialising it runs Magpie's
// `#[wasm_bindgen(start)]` entry point, which replaces the boot screen.
import init from "./pkg/magpie.js";

init().catch((error) => {
  console.error(error);
  document.getElementById("boot-status").textContent =
    "Magpie couldn't start in this browser. It needs WebGPU or WebGL2.";
});
