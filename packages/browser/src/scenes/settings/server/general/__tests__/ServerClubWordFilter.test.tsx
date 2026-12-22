import { fireEvent, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import ServerClubWordFilter from '../ServerClubWordFilter'

const mocks = vi.hoisted(() => ({ enabled: false, isPending: false }))

const mutate = vi.fn()

vi.mock('@stump/client', () => ({
	useGraphQLMutation: vi.fn(() => ({ mutate, isPending: mocks.isPending })),
	useSuspenseGraphQL: vi.fn(() => ({
		data: { serverConfig: { clubWordFilter: mocks.enabled } },
	})),
}))

vi.mock('@tanstack/react-query', () => ({
	useQueryClient: () => ({ setQueryData: vi.fn() }),
}))

vi.mock('@/hooks/useTranslate', () => ({
	useTranslate: () => ({ t: (key: string) => key, translate: (key: string) => key }),
}))

describe('ServerClubWordFilter', () => {
	beforeEach(() => {
		vi.clearAllMocks()
		mocks.enabled = false
		mocks.isPending = false
	})

	it('shows what the server has', () => {
		mocks.enabled = true
		render(<ServerClubWordFilter />)
		expect(screen.getByRole('switch').getAttribute('aria-checked')).toBe('true')
	})

	it('asks once for the other state when the switch itself is pressed', () => {
		render(<ServerClubWordFilter />)
		fireEvent.click(screen.getByRole('switch'))
		expect(mutate).toHaveBeenCalledTimes(1)
		expect(mutate).toHaveBeenCalledWith({ enabled: true })
	})

	it('turns off from the row', () => {
		mocks.enabled = true
		render(<ServerClubWordFilter />)
		fireEvent.click(screen.getByText(/clubWordFilter.label$/))
		expect(mutate).toHaveBeenCalledWith({ enabled: false })
	})

	it('waits for the answer before asking again', () => {
		mocks.isPending = true
		render(<ServerClubWordFilter />)
		fireEvent.click(screen.getByRole('switch'))
		expect(mutate).not.toHaveBeenCalled()
	})
})
