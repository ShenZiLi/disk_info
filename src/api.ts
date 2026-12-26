import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface Volume {
  letter: string;
  freeBytes: number;
}
export interface Metric {
  name: string;
  key: string;
  value: string;
  status: string;
  help: string;
}
export interface Drive {
  id: string;
  model: string;
  kind: string;
  size: string;
  volumes: Volume[];
  score: number | null;
  state: string;
  reason: string;
  level: 'good' | 'warn' | 'critical' | 'unknown';
  temp: number | null;
  hours: number | null;
  cycles: number | null;
  writtenTb: number | null;
  pending: number | null;
  metrics: Metric[];
}
export interface Config {
  vendor: string;
  protocol: 'responses' | 'chat' | 'anthropic' | 'gemini' | 'ollama';
  endpoint: string;
  model: string;
  includeSpeed: boolean;
}
export interface Spec {
  read: number | null;
  write: number | null;
  transfer: number | null;
  randomRead?: number | null;
  randomWrite?: number | null;
  endurance?: number | null;
  interface?: string | null;
  source: string;
  url: string;
  note: string;
}
export interface SavedSpec {
  saved?: boolean;
  at: string;
  spec: Spec;
}
export interface Speed {
  saved?: boolean;
  id: string;
  at: string;
  read: number;
  write: number;
  seqRead?: number | null;
  seqWrite?: number | null;
  volume: string;
  // "full" has four metrics; older records are random-only or sequential.
  mode?: 'full' | 'random' | 'sequential';
}
export interface Point {
  title: string;
  detail: string;
}
// Reports saved before numbered points existed remain plain text.
export type Section = Point[] | string;
export interface Analysis {
  saved?: boolean;
  id: string;
  at: string;
  service: string;
  snapshot: string;
  report: { finding: Section; advice: Section };
}
export interface Sample {
  at: string;
  temp: number;
}
export interface History {
  speeds: Speed[];
  analyses: Analysis[];
  spec: SavedSpec | null;
  temps: Sample[];
}
export interface Progress {
  id: string;
  percent: number;
  phase?: string;
  read: number | null;
  write: number | null;
  seqRead?: number | null;
  seqWrite?: number | null;
}
export type RecordKind = 'speed' | 'ai' | 'spec';

// Keep every command name and its wire types in one place. User data never enters templates as HTML.
export const api = {
  elevate: () => invoke<void>('restart_elevated'),
  scan: () => invoke<Drive[]>('scan'),
  history: (id: string) => invoke<History>('history', { id }),
  deleteRecord: (id: string, kind: RecordKind, recordId: string) =>
    invoke<void>('remove_record', { id, kind, recordId }),
  benchmark: (id: string, volume: string) => invoke<Speed>('benchmark', { id, volume }),
  cancel: (id: string) => invoke<void>('cancel_benchmark', { id }),
  onProgress: (callback: (p: Progress) => void) =>
    listen<Progress>('benchmark-progress', (e) => callback(e.payload)),
  config: () => invoke<Config | null>('get_config'),
  hasKey: (config: Config) => invoke<boolean>('has_key', { config }),
  saveConfig: (config: Config, key: string | null) => invoke<void>('save_config', { config, key }),
  models: (config: Config, key: string | null) => invoke<string[]>('models', { config, key }),
  analyze: (id: string) => invoke<Analysis>('analyze', { id }),
  lookup: (id: string) => invoke<SavedSpec>('lookup', { id }),
  openSource: (id: string) => invoke<void>('open_source', { id }),
  diagnostic: (id: string) => invoke<string>('diagnostic', { id }),
  copy: (id: string) => invoke<void>('copy_health', { id }),
};
export const errorText = (reason: unknown) => (reason instanceof Error ? reason.message : String(reason));
export const fmt = (n: number | null | undefined, digits = 1) =>
  n == null ? '—' : n.toLocaleString('en-US', { maximumFractionDigits: digits });
export const dateTime = (s: string) => new Date(s).toLocaleString('zh-CN', { hour12: false });
export const speedText = (n: number) => fmt(n) + ' MB/s';
export const speedMode = (item?: { mode?: string }) =>
  item?.mode === 'sequential' ? '旧版顺序' : item?.mode === 'random' ? '仅随机' : '四项';
export const iopsText = (n: number) =>
  n >= 1_000_000 ? fmt(n / 1_000_000, 2) + ' M IOPS' : n >= 1000 ? fmt(n / 1000, 1) + ' K IOPS' : fmt(n) + ' IOPS';
export const hoursText = (h: number | null | undefined, unit: 'hours' | 'days') =>
  unit === 'days' ? fmt(h == null ? null : h / 24) + ' 天' : fmt(h, 0) + ' 小时';
export const graphic = (drive: Drive) =>
  drive.kind === 'HDD' ? 'hdd' : drive.kind.includes('NVMe') ? 'nvme' : 'sata';
export const driveName = (drive: Drive) =>
  drive.volumes.length
    ? (drive.volumes.some((v) => v.letter === 'C:') ? '系统盘 ' : '本地盘 ') +
      '(' +
      drive.volumes.map((v) => v.letter).join(' ') +
      ')'
    : '无盘符';
export const reducedMotion = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;
