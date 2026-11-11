import { useGraphQLMutation, useSDK } from '@stump/client'
import { DropdownMenu, IconButton } from '@stump/components'
import { graphql, UserPermission } from '@stump/graphql'
import { useQueryClient } from '@tanstack/react-query'
import { Database, Lock, MoreVertical, Pencil, Search, Trash, Unlock } from 'lucide-react'
import { useCallback, useMemo } from 'react'
import { useNavigate } from 'react-router'
import { toast } from 'sonner'

import { useAppContext } from '@/context'
import { useTranslate } from '@/hooks/useTranslate'
import { usePaths } from '@/paths'

import { User } from './UserTable'

const lockMutation = graphql(`
	mutation UserActionMenuLockUser($id: ID!, $lock: Boolean!) {
		updateUserLockStatus(id: $id, lock: $lock) {
			id
			isLocked
		}
	}
`)

const deleteSessionsMutation = graphql(`
	mutation UserActionMenuDeleteUserSessions($id: ID!) {
		deleteUserSessions(id: $id)
	}
`)

type Props = {
	user: User
	onSelectForInspect: (user: User) => void
	onSelectForDeletion: (user: User) => void
}

export default function UserActionMenu({ user, onSelectForInspect, onSelectForDeletion }: Props) {
	const { t } = useTranslate()
	const paths = usePaths()
	const { sdk } = useSDK()
	const { isServerOwner, user: byUser, checkPermission } = useAppContext()

	const client = useQueryClient()
	const canManageUsers = checkPermission(UserPermission.ManageUsers)

	const { mutate: lockMutate } = useGraphQLMutation(lockMutation, {
		onSuccess: async () => {
			client.refetchQueries({ predicate: (query) => query.queryKey[0] === sdk.cacheKeys.users })
		},
		onError: (error) => {
			console.error(error)
			toast.error(t('scenes.settings.server.users.user-table.UserActionMenu.lockError'))
		},
	})

	const { mutateAsync: deleteSessions } = useGraphQLMutation(deleteSessionsMutation, {
		onError: (error) => {
			console.error(error)
			toast.error(t('scenes.settings.server.users.user-table.UserActionMenu.deleteSessionsError'))
		},
	})

	const navigate = useNavigate()
	const isSelf = byUser?.id === user.id

	const handleSetLockStatus = useCallback(
		async (lock: boolean) => lockMutate({ id: user.id, lock }),
		[lockMutate, user.id],
	)

	const handleClearUserSessions = useCallback(async () => {
		await deleteSessions({ id: user.id })
		if (isSelf) {
			navigate('/')
		} else {
			client.refetchQueries({ predicate: (query) => query.queryKey[0] === sdk.cacheKeys.users })
		}
	}, [client, deleteSessions, isSelf, navigate, sdk, user.id])

	const groups = useMemo(
		() => [
			{
				items: [
					{
						label: t('scenes.settings.server.users.user-table.UserActionMenu.inspect'),
						leftIcon: <Search />,
						onClick: () => onSelectForInspect(user),
					},
					{
						disabled: user.loginSessionsCount === 0,
						label: t('scenes.settings.server.users.user-table.UserActionMenu.clearSessions'),
						isDestructive: true,
						leftIcon: <Database />,
						onClick: handleClearUserSessions,
					},
				],
			},
			...(canManageUsers
				? [
						{
							items: [
								{
									label: t('scenes.settings.server.users.user-table.UserActionMenu.edit'),
									disabled: isSelf,
									leftIcon: <Pencil />,
									onClick: () => navigate(paths.updateUser(user.id)),
								} as const,
								{
									disabled: isSelf,
									label: t('scenes.settings.server.users.user-table.UserActionMenu.delete'),
									isDestructive: true,
									leftIcon: <Trash />,
									onClick: () => onSelectForDeletion(user),
								} as const,
								{
									disabled: isSelf || user.isServerOwner,
									label: `${user.isLocked ? 'Unlock' : 'Lock'} account`,
									leftIcon: user.isLocked ? (
										<Unlock className="mr-2 h-4 w-4" />
									) : (
										<Lock className="mr-2 h-4 w-4" />
									),
									onClick: () => handleSetLockStatus(!user.isLocked),
								} as const,
							],
						},
					]
				: []),
		],

		[
			user,
			isSelf,
			navigate,
			onSelectForInspect,
			handleClearUserSessions,
			handleSetLockStatus,
			onSelectForDeletion,
			canManageUsers,
			paths,
			t,
		],
	)

	if (!isServerOwner) {
		return null
	}

	return (
		<DropdownMenu
			groups={groups}
			trigger={
				<IconButton size="xs" variant="ghost">
					<MoreVertical className="h-4 w-4" />
				</IconButton>
			}
			align="end"
		/>
	)
}
