import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { parseRequest } from './worktree.ts';

const ROOT = '/work/childhood-commander';

describe('worktree', () => {
  describe('negative cases', () => {
    it('a_number_that_is_not_three_digits_is_refused', () => {
      for (const number of ['7', '0007', 'abc']) {
        assert.equal(parseRequest(['add', number, 'sorting-tabs'], ROOT).kind, 'refused', number);
      }
    });

    it('a_name_that_is_not_kebab_case_is_refused', () => {
      for (const name of ['Sorting', 'sorting_tabs', '../escape', '-x']) {
        assert.equal(parseRequest(['add', '007', name], ROOT).kind, 'refused', name);
      }
    });

    it('add_without_a_name_or_remove_with_one_is_refused', () => {
      assert.equal(parseRequest(['add', '007'], ROOT).kind, 'refused');
      assert.equal(parseRequest(['remove', '007', 'sorting-tabs'], ROOT).kind, 'refused');
    });

    it('an_unknown_verb_or_extra_arguments_are_refused', () => {
      assert.equal(parseRequest(['delete', '007'], ROOT).kind, 'refused');
      assert.equal(parseRequest(['add', '007', 'sorting-tabs', 'more'], ROOT).kind, 'refused');
      assert.equal(parseRequest([], ROOT).kind, 'refused');
    });
  });

  describe('positive cases', () => {
    it('add_names_the_branch_and_the_sibling_folder', () => {
      assert.deepEqual(parseRequest(['add', '007', 'sorting-tabs'], ROOT), {
        branch: 'feat/007-sorting-tabs',
        kind: 'add',
        path: '/work/childhood-commander-007',
      });
    });

    it('remove_names_the_sibling_folder', () => {
      assert.deepEqual(parseRequest(['remove', '007'], ROOT), {
        kind: 'remove',
        path: '/work/childhood-commander-007',
      });
    });
  });
});
