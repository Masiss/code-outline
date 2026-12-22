<template>
  <section class="inventory">
    <h1>{{ title }}</h1>
    <ul v-if="items.length">
      <li v-for="item in items" :key="item.id">{{ item.name }}</li>
    </ul>
  </section>
</template>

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

<style scoped lang="css">
.inventory { color: #333; }
.inventory h1 { font-size: 20px; }
</style>
