import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import { fromEdit, fromNew, buildFileDiff, fileName } from '../shared/diffEngine.ts'

describe('Diff Engine & Hunk Builder Suite', () => {
  it('1. fileName correctly extracts basename across POSIX and Windows paths', () => {
    assert.equal(fileName('c:\\projects\\NotchForYou\\src\\App.tsx'), 'App.tsx')
    assert.equal(fileName('/home/user/code/index.js'), 'index.js')
    assert.equal(fileName('single.ts'), 'single.ts')
  })

  it('2. fromEdit computes precise line diffs and hunks', () => {
    const oldCode = `function test() {\n  console.log("hello")\n  return 1\n}`
    const newCode = `function test() {\n  console.log("hello world")\n  console.log("extra line")\n  return 1\n}`
    const diff = fromEdit(oldCode, newCode, 'src/test.ts', 'session-1')

    assert.equal(diff.fileName, 'test.ts')
    assert.equal(diff.removed, 1)
    assert.equal(diff.added, 2)
    assert.equal(diff.isNewFile, false)
    assert.equal(diff.tooLarge, false)
    assert.ok(diff.hunks.length > 0)

    const lines = diff.hunks[0].lines
    const removedLine = lines.find((l) => l.kind === 'removed')
    const addedLines = lines.filter((l) => l.kind === 'added')

    assert.ok(removedLine)
    assert.equal(removedLine?.text, '  console.log("hello")')
    assert.equal(addedLines.length, 2)
    assert.equal(addedLines[0].text, '  console.log("hello world")')
  })

  it('3. fromNew marks isNewFile and counts all lines as added', () => {
    const content = `import React from 'react'\n\nexport const Banner = () => <div>Banner</div>`
    const diff = fromNew(content, 'components/Banner.tsx', 'session-1')

    assert.equal(diff.isNewFile, true)
    assert.equal(diff.added, 3)
    assert.equal(diff.removed, 0)
    assert.equal(diff.hunks.length, 1)
    assert.equal(diff.hunks[0].lines.length, 3)
  })

  it('4. buildFileDiff parses Claude Code Edit and Antigravity edit_file', () => {
    // Claude Code Edit
    const claudeDiff = buildFileDiff(
      'Edit',
      {
        file_path: 'src/config.ts',
        old_string: 'const PORT = 3000',
        new_string: 'const PORT = 8080',
      },
      'session-claude',
    )
    assert.ok(claudeDiff)
    assert.equal(claudeDiff?.fileName, 'config.ts')
    assert.equal(claudeDiff?.added, 1)
    assert.equal(claudeDiff?.removed, 1)

    // Antigravity edit_file
    const agDiff = buildFileDiff(
      'edit_file',
      {
        Path: 'c:\\app\\main.py',
        Target: 'def old():\n    pass',
        Replacement: 'def new():\n    return True',
      },
      'session-ag',
    )
    assert.ok(agDiff)
    assert.equal(agDiff?.fileName, 'main.py')
    assert.equal(agDiff?.added, 2)
    assert.equal(agDiff?.removed, 2)
  })
})
