import { memberRoleName } from '../memberRole'

const t = (key: string) => `t:${key.split('.').at(-2)}`

describe('memberRoleName', () => {
	it("translates the server's default names, which are always English", () => {
		expect(memberRoleName('MEMBER', { MEMBER: 'Member' }, t)).toBe('t:member')
		expect(memberRoleName('ADMIN', undefined, t)).toBe('t:admin')
	})

	it("keeps the club's own name for a role", () => {
		expect(memberRoleName('MEMBER', { MEMBER: 'Лапка' }, t)).toBe('Лапка')
	})
})
