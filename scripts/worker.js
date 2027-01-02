import init, * as probe from "./probe.js";
const start = performance.now();
const wasm = await init();
postMessage({ cold_ms: performance.now() - start, bytes: wasm.memory.buffer.byteLength });
onmessage = ({ data: [mode, seed, mask] }) => {
    const start = performance.now();
    try {
        const row = mode === "fidelity" ? probe.fidelity(seed) : probe.execute(mode, seed, mask);
        const ms = performance.now() - start;
        postMessage({ ...JSON.parse(row), ms, bytes: wasm.memory.buffer.byteLength });
    } catch (err) {
        postMessage({ status: "trap", error: String(err), stack: err.stack, bytes: wasm.memory.buffer.byteLength, seed });
    }
};
