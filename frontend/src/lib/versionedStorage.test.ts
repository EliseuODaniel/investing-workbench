import { beforeEach, describe, expect, it } from 'vitest';

import { readVersionedStorage, writeVersionedStorage } from './versionedStorage';

const options = {
  key: 'test.items.v2',
  legacyKeys: ['test.items.v1'],
  schemaVersion: 2,
  parse: (value: unknown) =>
    Array.isArray(value) && value.every((item) => typeof item === 'string')
      ? value
      : null,
};

describe('versionedStorage', () => {
  beforeEach(() => window.localStorage.clear());

  it('wraps new values in a versioned envelope', () => {
    expect(writeVersionedStorage(options, ['one'])).toBe(true);

    expect(JSON.parse(window.localStorage.getItem(options.key) ?? '{}')).toMatchObject({
      schema_version: 2,
      data: ['one'],
    });
  });

  it('migrates a legacy raw payload without discarding the original', () => {
    window.localStorage.setItem('test.items.v1', JSON.stringify(['legacy']));

    expect(readVersionedStorage(options)).toEqual(['legacy']);
    expect(JSON.parse(window.localStorage.getItem(options.key) ?? '{}')).toMatchObject({
      schema_version: 2,
      data: ['legacy'],
    });
    expect(window.localStorage.getItem('test.items.v1')).not.toBeNull();
  });

  it('ignores malformed or schema-incompatible values', () => {
    window.localStorage.setItem(options.key, '{broken');
    window.localStorage.setItem('test.items.v1', JSON.stringify([42]));

    expect(readVersionedStorage(options)).toBeNull();
  });
});
