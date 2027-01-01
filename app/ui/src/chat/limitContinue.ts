type Send = (text: string) => void;

const senders = new Map<string, Send>();

/** Lets a continue at a plan limit's reset go through the chat's own send path. */
export function registerSender(key: string, send: Send): () => void {
  senders.set(key, send);
  return () => {
    if (senders.get(key) === send) senders.delete(key);
  };
}
