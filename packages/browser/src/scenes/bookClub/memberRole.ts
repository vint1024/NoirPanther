import upperFirst from 'lodash/upperFirst'

/** The names the server gives the roles of a club that has not chosen its own — always English */
const DEFAULT_NAMES: Record<string, string> = {
	ADMIN: 'Admin',
	CREATOR: 'Creator',
	MEMBER: 'Member',
	MODERATOR: 'Moderator',
}

/**
 * What to call a member's role: the club's own name for it, or the default one in the reader's
 * language
 */
export function memberRoleName(
	role: string,
	spec: Partial<Record<string, string>> | null | undefined,
	t: (key: string) => string,
): string {
	const own = spec?.[role]
	if (own && own !== DEFAULT_NAMES[role]) return own
	return role in DEFAULT_NAMES
		? t(`createOrUpdateBookClubForm.fields.member_role_spec.${role.toLowerCase()}.label`)
		: upperFirst(role.toLowerCase())
}
