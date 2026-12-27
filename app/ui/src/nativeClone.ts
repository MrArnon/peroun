// The markdown pipeline's clone polyfill only ever calls the native one, which every supported
// webview has; this leaves the polyfill out of the first chunk.
export default (value: unknown) => structuredClone(value);
