import type { TableRows } from "../../api";

export const PAGE_ROWS = 500;
export const MAX_PAGES = 20;

type Row = (string | null)[];

export class PageCache {
  private pages = new Map<number, Row[]>();
  private loading = new Map<number, Promise<void>>();
  private epoch = 0;

  constructor(private readonly load: (offset: number) => Promise<TableRows>) {}

  row(index: number): Row | undefined {
    return this.pages.get(Math.floor(index / PAGE_ROWS))?.[index % PAGE_ROWS];
  }

  async need(first: number, last: number): Promise<void> {
    const lo = Math.floor(Math.max(first, 0) / PAGE_ROWS);
    const hi = Math.floor(Math.max(last, first, 0) / PAGE_ROWS);
    const epoch = this.epoch;
    const jobs: Promise<void>[] = [];
    for (let page = lo; page <= hi; page++) {
      if (!this.pages.has(page)) jobs.push(this.loading.get(page) ?? this.start(page));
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
    this.loading.clear();
  }

  private start(page: number): Promise<void> {
    const epoch = this.epoch;
    const job = this.load(page * PAGE_ROWS)
      .then((answer) => {
        if (epoch === this.epoch) this.pages.set(page, answer.rows);
      })
      .finally(() => {
        if (this.loading.get(page) === job) this.loading.delete(page);
      });
    this.loading.set(page, job);
    return job;
  }
}
