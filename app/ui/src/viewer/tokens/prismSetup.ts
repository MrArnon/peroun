// Read by the library when it loads: no highlighting on its own, no answers to foreign messages.
(globalThis as { Prism?: unknown }).Prism = { manual: true, disableWorkerMessageHandler: true };

export {};
