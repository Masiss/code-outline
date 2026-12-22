<script lang="ts">
import { EventEmitter } from "node:events";

export interface User<T extends string = string> {
  readonly id: T;
  name: string;
  roles?: string[];
}

export type Result<T> = { ok: true; value: T } | { ok: false; error: Error };

export enum State { Idle, Loading = 2, Ready }

export abstract class Repository<T extends { id: string }> extends EventEmitter implements Iterable<T> {
  protected readonly items = new Map<string, T>();
  constructor(public readonly name: string) { super(); }
  abstract load(id: string): Promise<T | undefined>;
  *[Symbol.iterator](): Iterator<T> {
    yield* this.items.values();
  }
}

export async function run<T extends { id: string }>(repo: Repository<T>, id: string): Promise<Result<T>> {
  const item = await repo.load(id);
  if (item === undefined) {
    return { ok: false, error: new Error(`missing ${id}`) };
  }
  return { ok: true, value: item };
}
</script>

<section class="inventory">
  <h1>{title}</h1>
  {#each items as item (item.id)}
    <article data-kind={item.kind}>
      <strong>{item.name}</strong>
    </article>
  {/each}
</section>

<style>
  .inventory { color: #222; }
</style>
