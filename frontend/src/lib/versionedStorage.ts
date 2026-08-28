import { z } from 'zod';

const envelopeSchema = z.object({
  schema_version: z.number().int().positive(),
  updated_at: z.string(),
  data: z.unknown(),
});

interface VersionedStorageOptions<T> {
  key: string;
  legacyKeys?: string[];
  schemaVersion: number;
  parse: (value: unknown) => T | null;
}

export const readVersionedStorage = <T>(
  options: VersionedStorageOptions<T>
): T | null => {
  if (typeof window === 'undefined') {
    return null;
  }
  const keys = [options.key, ...(options.legacyKeys ?? [])];
  for (const key of keys) {
    try {
      const raw = window.localStorage.getItem(key);
      if (!raw) {
        continue;
      }
      const decoded: unknown = JSON.parse(raw);
      const envelope = envelopeSchema.safeParse(decoded);
      const parsed = options.parse(envelope.success ? envelope.data.data : decoded);
      if (parsed === null) {
        continue;
      }
      if (
        key !== options.key ||
        !envelope.success ||
        envelope.data.schema_version !== options.schemaVersion
      ) {
        writeVersionedStorage(options, parsed);
      }
      return parsed;
    } catch {
      // A broken convenience cache is ignored; remote persistence remains authoritative.
    }
  }
  return null;
};

export const writeVersionedStorage = <T>(
  options: Pick<VersionedStorageOptions<T>, 'key' | 'schemaVersion'>,
  data: T
): boolean => {
  if (typeof window === 'undefined') {
    return false;
  }
  try {
    window.localStorage.setItem(
      options.key,
      JSON.stringify({
        schema_version: options.schemaVersion,
        updated_at: new Date().toISOString(),
        data,
      })
    );
    return true;
  } catch {
    return false;
  }
};
