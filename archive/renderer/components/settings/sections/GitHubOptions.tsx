import React, { useCallback, useEffect, useState } from 'react'
import type { GitHubPulse } from '../../../../shared/types/github'
import { GitMark } from '../../widgets/GitParts'
import { Disclosure, Group, PillButton, Row, TextField } from '../controls'

/**
 * The GitHub widgets' setup: a token (for pull requests, reviews and contributions) and
 * the folder of the repository the Local Git widget reads. The token is write-only here:
 * it goes to the main process and is never read back into this page, only whether one is
 * saved and whose it is. Nothing is fetched, and no sample data is shown, until it is set.
 */
export const GitHubOptions: React.FC = () => {
  const [hasToken, setHasToken] = useState<boolean | null>(null)
  const [login, setLogin] = useState<string | undefined>()
  const [failed, setFailed] = useState(false)
  const [repo, setRepo] = useState('')
  /** Bumped after saving, so the field starts empty again. */
  const [saved, setSaved] = useState(0)

  const refresh = useCallback(async () => {
    const has = Boolean(await window.bridge?.invoke<boolean>('github:has-token'))
    setHasToken(has)
    setRepo((await window.bridge?.invoke<string>('github:get-repo-path')) ?? '')
    if (!has) {
      setLogin(undefined)
      setFailed(false)
      return
    }
    // Who the token belongs to, which is also how a wrong one shows up.
    const pulse = await window.bridge?.invoke<GitHubPulse>('github:get-pulse')
    setLogin(pulse?.login)
    setFailed(Boolean(pulse?.failed))
  }, [])

  useEffect(() => {
    void refresh()
  }, [refresh])

  const saveToken = async (value: string) => {
    const token = value.trim()
    if (!token) return
    await window.bridge?.invoke('github:set-token', token)
    setSaved((n) => n + 1)
    await refresh()
  }

  const status = hasToken === null ? undefined : !hasToken ? 'Add a token' : failed ? "Can't connect" : login ? `@${login}` : 'Token saved'
  const folder = repo.split(/[\\/]/).filter(Boolean).pop()

  return (
    <Disclosure id="opt-github" title="GitHub" icon={<GitMark />} tint="bg-[#3a3a3e]" status={status} todo={hasToken === false || failed}>
      <Group note="Create a token on github.com (a classic token with the repo and read:user scopes, or a fine-grained one that can read your repositories and pull requests). It is stored on this PC and only ever sent to api.github.com, and only while a GitHub widget is on.">
        <Row
          title="Token"
          detail={hasToken ? (failed ? "GitHub didn't accept it. Paste a new one." : 'Saved. Paste a new one to replace it.') : 'Needed for the GitHub and Contributions widgets'}
          below={
            <div className="flex w-full items-center gap-2">
              <TextField key={saved} type="password" label="GitHub token" placeholder="ghp_… or github_pat_…" onCommit={(value) => void saveToken(value)} />
              {hasToken && (
                <PillButton
                  tone="danger"
                  onClick={() => {
                    void window.bridge?.invoke('github:set-token', '').then(refresh)
                  }}
                >
                  Remove
                </PillButton>
              )}
            </div>
          }
        />
        <Row title="Create a token" detail="Opens github.com/settings/tokens">
          <PillButton onClick={() => void window.bridge?.invoke('github:open-url', 'https://github.com/settings/tokens')}>Open</PillButton>
        </Row>
      </Group>
      <Group note="The Local Git widget reads this folder's branch, changes and last commit. It stays on this PC.">
        <Row title="Local repository" detail={folder ? `${folder}` : 'None chosen'}>
          <span className="flex shrink-0 gap-1.5">
            <PillButton onClick={() => void window.bridge?.invoke<string | null>('github:pick-repo').then((picked) => picked && setRepo(picked))}>{repo ? 'Change' : 'Choose'}</PillButton>
            {repo && (
              <PillButton
                onClick={() => {
                  void window.bridge?.invoke('github:clear-repo').then(() => setRepo(''))
                }}
              >
                Clear
              </PillButton>
            )}
          </span>
        </Row>
      </Group>
    </Disclosure>
  )
}
