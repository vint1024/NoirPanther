import { useGraphQLMutation, useSuspenseGraphQL } from '@stump/client'
import { NewCard, RawSwitch } from '@stump/components'
import { graphql } from '@stump/graphql'
import { useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { useTranslate } from '@/hooks/useTranslate'

const mutation = graphql(`
	mutation ServerClubWordFilterUpdate($enabled: Boolean!) {
		updateClubWordFilter(enabled: $enabled) {
			clubWordFilter
		}
	}
`)

const query = graphql(`
	query ServerClubWordFilter {
		serverConfig {
			clubWordFilter
		}
	}
`)

const queryKey = ['serverConfig', 'clubWordFilter']

/** NoirPanther: whether the book clubs refuse messages with obscene words, slurs and threats */
export default function ServerClubWordFilter() {
	const { t, translate } = useTranslate()

	const client = useQueryClient()
	const {
		data: { serverConfig },
	} = useSuspenseGraphQL(query, queryKey)

	const { mutate: update, isPending } = useGraphQLMutation(mutation, {
		onSuccess: (data) => {
			client.setQueryData(queryKey, {
				serverConfig: { clubWordFilter: data.updateClubWordFilter.clubWordFilter },
			})
		},
		onError: (error) => {
			toast.error(t(getKey('updateFailed')), {
				description:
					error instanceof Error ? error.message : translate('shared.common.unknownError'),
			})
		},
	})

	const enabled = serverConfig.clubWordFilter
	const toggle = () => {
		if (!isPending) {
			update({ enabled: !enabled })
		}
	}

	return (
		<NewCard.Row
			label={t(getKey('label'))}
			description={t(getKey('description'))}
			onClick={toggle}
			className="flex-row items-center justify-between"
		>
			{/* The row takes the click, the switch's own included: one press, one request */}
			<RawSwitch id="clubWordFilter" aria-label={t(getKey('label'))} checked={enabled} />
		</NewCard.Row>
	)
}

const LOCALE_BASE = 'settingsScene.server/general.sections.serverConfig.clubWordFilter'
const getKey = (key: string) => `${LOCALE_BASE}.${key}`
