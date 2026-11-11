import { Button, DropdownMenu } from '@stump/components'
import { MoreVertical, Trash } from 'lucide-react'

import { useTranslate } from '@/hooks/useTranslate'

type Props = {
	onSelectForRemoval: () => void
}

export default function MemberActionMenu({ onSelectForRemoval }: Props) {
	const { t } = useTranslate()
	return (
		<div className="pr-2 flex flex-1 justify-end">
			<DropdownMenu
				groups={[
					{
						items: [
							{
								label: t('scenes.bookClub.tabs.settings.members.MemberActionMenu.remove'),
								leftIcon: <Trash />,
								onClick: onSelectForRemoval,
							},
						],
					},
				]}
				trigger={
					<Button size="icon" variant="ghost" className="shrink-0">
						<MoreVertical className="h-4 w-4" />
					</Button>
				}
				align="end"
			/>
		</div>
	)
}
