// What to type for each state is in src/mocks/cards.ts.
import { expect, test, type Page } from '@playwright/test'

const blank = (page: Page) => page.getByRole('textbox', { name: 'Missing word' })

async function start(page: Page) {
  await page.goto('/')
  await expect(page.getByRole('button', { name: 'Start' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(blank(page)).toBeFocused()
}

/** Types on the keyboard only, as a user would. */
async function answer(page: Page, text: string) {
  await page.keyboard.type(text)
  await page.keyboard.press('Enter')
}

test('a whole session, by keyboard only', async ({ page }) => {
  // Short enough for the list of words to outgrow it.
  await page.setViewportSize({ width: 1280, height: 620 })
  await start(page)
  await expect(page.getByText('1 review due, 10 new words left')).toBeVisible()

  // A near miss, then a wrong answer.
  await answer(page, 'subtel')
  await expect(page.getByRole('alert')).toHaveText('Almost. Check the spelling')
  await expect(blank(page)).toHaveValue('subtel')
  await page.keyboard.press('ControlOrMeta+a')
  await answer(page, 'sly')
  await expect(page.getByText('You typed sly')).toBeVisible()
  await expect(blank(page)).toHaveValue('')

  // The next card needs the right word first.
  await answer(page, 'sub')
  await expect(page.getByText('You typed sly')).toBeVisible()
  await answer(page, 'tle')

  for (const word of ['obtain', 'variance', 'consensus', 'paradigm', 'hypothesis']) {
    await expect(blank(page)).toHaveValue('')
    await expect(page.getByText('1 missed')).toBeVisible()
    await answer(page, word)
    await expect(page.getByRole('status')).toContainText('Correct. Back in 5 days.')
    await page.keyboard.press('Enter')
  }

  // The missed word is back, with another sentence, and is not in the list.
  await expect(page.locator('.sentence')).toContainText('difference between the two words')
  await expect(page.locator('.side')).not.toContainText('subtle')
  await answer(page, 'subtle')
  await expect(page.locator('.side')).toContainText('subtle')
  await expect(page.getByText('1 missed')).toBeHidden()
  await page.keyboard.press('Enter')

  for (const word of ['allocate', 'diminish', 'ambiguous', 'empirical', 'inhibit']) {
    await answer(page, word)
    await expect(page.getByRole('status')).toContainText('Correct.')
    await page.keyboard.press('Enter')
  }

  await expect(page.getByRole('heading', { name: 'All caught up' })).toBeVisible()
  // The list scrolls by itself, or it would push the buttons out of view.
  expect(
    await page.evaluate(() => document.documentElement.scrollHeight - window.innerHeight),
  ).toBe(0)
  await expect(page.getByText('You practised 11 words this session.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Learn 10 more' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByText('plural noun')).toBeVisible()
})

test('the hint and giving up have keys', async ({ page }) => {
  await start(page)
  await page.keyboard.press('/')
  await expect(page.getByText('Starts with s, ends with e')).toBeVisible()
  await expect(blank(page)).toHaveValue('')
  await page.keyboard.press('Shift+Enter')
  await expect(page.getByRole('status')).toContainText('Here it is.')
  await expect(page.getByRole('status')).toContainText('The answer is subtle.')
})

test('holding Enter does not run past the result', async ({ page }) => {
  await start(page)
  await page.keyboard.type('subtle')
  await page.keyboard.down('Enter')
  await expect(page.getByRole('status')).toContainText('Correct.')
  await page.keyboard.down('Enter')
  await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await expect(page.getByRole('status')).toContainText('Correct.')
})

test('keys that confirm an input-method candidate do nothing else', async ({ page }) => {
  await start(page)
  await page.keyboard.type('sub')
  for (const init of [{ isComposing: true }, { keyCode: 229 }]) {
    for (const key of ['/', 'Enter']) {
      await blank(page).dispatchEvent('keydown', { key, shiftKey: true, bubbles: true, ...init })
    }
  }
  await expect(page.getByText('Starts with')).toBeHidden()
  await expect(page.getByRole('status')).toHaveText('Review')
})

test('a lost reply can be sent again, unchanged', async ({ page }) => {
  await start(page)
  // Stands in for the connection: the mock itself never sees the first attempt.
  await page.evaluate(() => {
    const real = window.fetch
    const bodies: string[] = []
    Object.assign(window, { bodies })
    window.fetch = async (input, init) => {
      if (input instanceof Request && input.url.endsWith('/attempts')) {
        bodies.push(await input.clone().text())
        if (bodies.length === 1) throw new TypeError('offline')
      }
      return real(input, init)
    }
  })
  await answer(page, 'subtle')
  await expect(page.getByRole('alert')).toContainText('Could not reach the server.')
  await expect(blank(page)).toHaveValue('subtle')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('status')).toContainText('Correct.')
  const bodies = await page.evaluate(() => (window as unknown as { bodies: string[] }).bodies)
  expect(bodies.length).toBeGreaterThan(1)
  expect(new Set(bodies).size).toBe(1)
})

test('practice goes on without audio', async ({ page }) => {
  await start(page)
  const before = ['subtle', 'obtain', 'variance', 'consensus', 'paradigm', 'hypothesis', 'allocate']
  for (const word of before) {
    await answer(page, word)
    await expect(page.getByRole('button', { name: 'Play again' })).toBeVisible()
    await page.keyboard.press('Enter')
  }
  await answer(page, 'diminish')
  await expect(page.getByText('The audio did not load.')).toBeVisible()
  await page.keyboard.press('Enter')
  await answer(page, 'ambiguous')
  await expect(page.getByRole('status')).toContainText('Correct.')
  await expect(page.getByRole('button', { name: 'Play again' })).toBeHidden()
})

for (const width of [390, 800, 1440]) {
  test(`the sentence stays until the answer is right, at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await start(page)
    const box = () => page.locator('.blank').boundingBox()
    const before = (await box())!
    await answer(page, 'sly')
    await expect(page.getByText('You typed sly')).toBeVisible()
    expect(await box()).toEqual(before)
    await answer(page, 'subtle')
    await expect(blank(page)).toHaveValue('')
    // Another word, and the same width.
    const next = (await box())!
    expect(next.width).toBe(before.width)
    await answer(page, 'obtain')
    await expect(page.getByRole('status')).toContainText('Correct.')
    // No gap is left behind the word.
    const gap = await page.locator('.blank').evaluate((blank) => {
      const word = blank.querySelector('.blank-word')!
      return blank.getBoundingClientRect().right - word.getBoundingClientRect().right
    })
    expect(gap).toBeCloseTo(0, 0)
    expect((await box())!.width).toBeLessThan(next.width)
  })

  test(`no space is left after the answer is given, at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await start(page)
    const blankWidth = async () => (await page.locator('.blank').boundingBox())!.width
    const question = await blankWidth()
    await page.keyboard.press('Shift+Enter')
    await expect(page.getByRole('status')).toContainText('Here it is.')
    const shown = await blankWidth()
    // As wide as the word and its padding.
    const word = await page.locator('.blank').evaluate((blank) => {
      const range = document.createRange()
      range.selectNodeContents(blank.querySelector('.blank-word')!)
      const { paddingLeft, paddingRight } = getComputedStyle(blank.querySelector('input')!)
      return range.getBoundingClientRect().width + parseFloat(paddingLeft) + parseFloat(paddingRight)
    })
    expect(shown).toBeLessThan(question)
    expect(shown).toBeCloseTo(word, 0)

    // The sentence stays while the word is typed, and after a slip.
    for (const text of ['x', 'sub', 'subtle']) {
      await blank(page).fill(text)
      expect(await blankWidth()).toBeCloseTo(shown, 0)
    }
    // Longer text stays readable.
    await blank(page).fill('subtlexxxxxx')
    expect(await blankWidth()).toBeGreaterThan(shown)

    await blank(page).fill('subtle')
    await page.keyboard.press('Enter')
    await expect(blank(page)).toHaveValue('')
    expect(await blankWidth()).toBe(question)
  })

  test(`the hint is inside the blank, at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await start(page)
    const left = page.locator('.blank-left')
    const line = page.locator('.hint')
    const box = () => page.locator('.blank').boundingBox()
    const before = await box()

    await page.keyboard.press('/')
    await expect(left).toHaveText('s…e')
    await expect(line).toHaveClass(/visually-hidden/)
    await expect(blank(page)).toHaveValue('')
    await expect(blank(page)).toHaveAccessibleDescription(/Starts with s, ends with e/)

    for (const [text, rest] of [
      ['su', '…e'],
      ['subtle', ''],
    ]) {
      await blank(page).fill(text)
      await expect(left).toHaveText(rest)
      await expect(line).toHaveClass(/visually-hidden/)
      expect(await box()).toEqual(before)
    }

    // The blank cannot show the hint behind other letters, so the line does.
    await blank(page).fill('x')
    await expect(left).toHaveCount(0)
    await expect(line).not.toHaveClass(/visually-hidden/)
    expect(await box()).toEqual(before)

    await page.keyboard.press('Shift+Enter')
    await expect(page.getByRole('status')).toContainText('Here it is.')
    await expect(left).toHaveCount(0)
    await expect(line).toHaveCount(0)
  })

  test(`the hint does not widen the blank, at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await start(page)
    const box = () => page.locator('.blank').boundingBox()
    await blank(page).fill('subtlesubtlesubtles')
    const before = await box()
    await page.keyboard.press('/')
    await expect(page.locator('.blank-left')).toHaveText('…e')
    expect(await box()).toEqual(before)
    await expect(page.locator('.blank-hint')).toHaveCSS('overflow', 'hidden')
  })
}

test('settings are checked and saved', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('link', { name: 'Settings' }).click()
  const field = page.getByLabel('New words per day')
  await field.fill('101')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Enter a whole number from 0 to 100.')).toBeVisible()
  await field.fill('3')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Saved.')).toBeVisible()
  await page.getByRole('link', { name: 'open-cloze' }).click()
  await expect(page.getByText('3 new words left today')).toBeVisible()
})

test('the credits link to the sources and the source code', async ({ page }) => {
  await page.goto('/credits')
  for (const name of ['Tatoeba', 'Kokoro 82M', 'New Academic Word List 1.2', 'source code']) {
    await expect(page.getByRole('link', { name, exact: true })).toHaveAttribute('href', /^https:/)
  }
})

test('the hint shows a changed ending', async ({ page }) => {
  await page.goto('/practice')
  await expect(blank(page)).toBeFocused()
  const words = ['subtle', 'obtain', 'variance', 'consensus', 'paradigm', 'hypothesis']
  words.push('allocate', 'diminish', 'ambiguous', 'empirical', 'inhibit')
  for (const word of words) {
    await answer(page, word)
    await expect(page.getByRole('status')).toContainText('Correct.')
    await page.keyboard.press('Enter')
  }
  await page.getByRole('button', { name: 'Learn 10 more' }).click()
  await page.getByRole('button', { name: 'Hint' }).click()
  await expect(page.getByText('Starts with c, ends with ia')).toBeVisible()
  await expect(blank(page)).toBeFocused()
})

test('an alternative word clears the blank and shows the first letter without a Hard penalty', async ({
  page,
}) => {
  await start(page)
  await answer(page, 'subtle')
  await expect(page.getByRole('status')).toContainText('Correct.')
  await page.keyboard.press('Enter')

  const box = () => page.locator('.blank').boundingBox()
  const before = (await box())!
  // The polite live region is mounted before the cue arrives so screen readers announce it.
  await expect(page.locator('#clue [aria-live="polite"]')).toBeAttached()

  await answer(page, 'get')
  await expect(page.getByRole('alert')).toHaveText('That fits too. Try another word.')
  await expect(blank(page)).toHaveValue('')
  await expect(blank(page)).toBeFocused()
  await expect(page.locator('.blank-hint')).toHaveText('O…')
  await expect(page.locator('#clue [aria-live="polite"] .hint')).toHaveText('Starts with O')
  await expect(page.locator('#clue [aria-live="polite"] .hint')).toHaveClass(/visually-hidden/)
  await expect(page.getByRole('button', { name: 'Hint' })).toBeEnabled()
  expect((await box())!.width).toBe(before.width)

  // Typing a different first letter falls back to showing the cue visibly under the clue.
  await blank(page).fill('x')
  await expect(page.locator('.blank-left')).toHaveCount(0)
  await expect(page.locator('#clue [aria-live="polite"] .hint')).not.toHaveClass(/visually-hidden/)

  await blank(page).fill('Obtain')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('status')).toContainText('Correct. Back in 5 days.')
})
