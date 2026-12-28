import type { TableRows } from "../../api";

export const PAGE_ROWS = 500;
export const MAX_PAGES = 20;

type Row = (string | null)[];
type Page = { rows: Row[]; numbers: number[] | undefined };

export class PageCache {
  private pages = new Map<number, Page>();
  // Pages kept on screen until a fresh answer replaces them.
  private stalePages = new Set<number>();
  private loading = new Map<number, Promise<void>>();
  private epoch = 0;

  constructor(private readonly load: (offset: number) => Promise<TableRows>) {}

  row(index: number): Row | undefined {
    return this.pages.get(Math.floor(index / PAGE_ROWS))?.rows[index % PAGE_ROWS];
  }

  // The row's place in the file; the index itself when the core sends no numbers.
  number(index: number): number | undefined {
    const page = this.pages.get(Math.floor(index / PAGE_ROWS));
    if (!page || page.rows[index % PAGE_ROWS] === undefined) return undefined;
    return page.numbers?.[index % PAGE_ROWS] ?? index;
  }

  async need(first: number, last: number): Promise<void> {
    const lo = Math.floor(Math.max(first, 0) / PAGE_ROWS);
    const hi = Math.floor(Math.max(last, first, 0) / PAGE_ROWS);
    const epoch = this.epoch;
    const jobs: Promise<void>[] = [];
    for (let page = lo; page <= hi; page++) {
      if (!this.pages.has(page) || this.stalePages.has(page))
        jobs.push(this.loading.get(page) ?? this.start(page));
    }
    await Promise.all(jobs);
    if (epoch !== this.epoch) return;
    const middle = (lo + hi) / 2;
    while (this.pages.size > MAX_PAGES) {
      let far = -1;
      for (const page of this.pages.keys()) {
        if (far < 0) far = page;
        if (Math.abs(page - middle) > Math.abs(far - middle)) far = page;
      }
      this.pages.delete(far);
    }
  }

  clear(): void {
    this.epoch++;
    this.pages.clear();
    this.stalePages.clear();
    this.loading.clear();
  }

  // The next need reads every page again; the old rows show until then.
  stale(): void {
    this.epoch++;
    this.loading.clear();
    for (const page of this.pages.keys()) this.stalePages.add(page);
  }

  private start(page: number): Promise<void> {
    const epoch = this.epoch;
    const job = this.load(page * PAGE_ROWS)
      .then((answer) => {
        if (epoch !== this.epoch) return;
        this.pages.set(page, { rows: answer.rows, numbers: answer.numbers });
        this.stalePages.delete(page);
      })
      .finally(() => {
        if (this.loading.get(page) === job) this.loading.delete(page);
      });
    this.loading.set(page, job);
    return job;
  }
}
