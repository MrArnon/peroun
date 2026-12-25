type Attaching = typeof import("./attaching");

let loading: Promise<Attaching> | undefined;
/** Set once the attaching chunk has loaded, so a later composer renders it at once. */
export let attaching: Attaching | undefined;

// One chunk outside the first one; the composer starts it on first use.
export const loadAttaching = () =>
  (loading ??= import("./attaching").then(
    (m) => (attaching = m),
    (e) => {
      loading = undefined;
      throw e;
    },
  ));
