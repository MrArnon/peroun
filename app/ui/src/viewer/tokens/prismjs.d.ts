declare module "prismjs" {
  const Prism: {
    languages: Record<string, unknown>;
    tokenize(text: string, grammar: unknown): import("./flatten").PrismToken[];
  };
  export default Prism;
}

declare module "prismjs/components/*";
