import { createContext } from "react";

/** Opens a newly saved item in an editor tab; the view gives it to its forms. */
export const OpenItem = createContext<(itemId: string) => void>(() => {});
