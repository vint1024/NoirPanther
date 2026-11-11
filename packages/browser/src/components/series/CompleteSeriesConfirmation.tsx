import { Alert, AlertTitle, ConfirmationModal } from '@stump/components'
import { AlertTriangle } from 'lucide-react'

import { useTranslate } from '@/hooks/useTranslate'

type Props = {
	isOpen: boolean
	onCancel: () => void
	onConfirm: () => void
}

export function CompleteSeriesConfirmation({ isOpen, onCancel, onConfirm }: Props) {
	const { t, translate } = useTranslate()

	return (
		<ConfirmationModal
			title={t('scenes.series.CompleteSeriesConfirmation.title')}
			description={t('scenes.series.CompleteSeriesConfirmation.description')}
			isOpen={isOpen}
			onClose={onCancel}
			onConfirm={onConfirm}
			confirmVariant="destructive"
		>
			<Alert>
				<AlertTriangle />
				<AlertTitle>{translate('shared.common.thisActionCannotBeUndone')}</AlertTitle>
				{/*nuance here, "cannot be undone" in the sense that if you already had progression then
				you won't be able to untangle it in bulk*/}
			</Alert>
		</ConfirmationModal>
	)
}
