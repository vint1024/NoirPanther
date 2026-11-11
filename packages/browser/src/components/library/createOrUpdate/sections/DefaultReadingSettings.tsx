import { Label, NativeSelect, Text } from '@stump/components'
import { useFormContext } from 'react-hook-form'

import { useTranslate } from '@/hooks/useTranslate'

import { CreateOrUpdateLibrarySchema } from '../schema'

export default function DefaultReadingSettings() {
	const form = useFormContext<CreateOrUpdateLibrarySchema>()

	const { t, translate } = useTranslate()

	return (
		<>
			<div className="gap-2 flex items-center">
				<div className="gap-2 flex flex-col">
					<Label>{t(getKey('imageScaling.label'))}</Label>
					<NativeSelect
						options={[
							{
								label: t('components.readers.imageBased.container.ImageScalingSelect.auto'),
								value: 'AUTO',
							},
							{
								label: t('components.readers.imageBased.container.ImageScalingSelect.height'),
								value: 'HEIGHT',
							},
							{
								label: t('components.readers.imageBased.container.ImageScalingSelect.width'),
								value: 'WIDTH',
							},
							{
								label: t('components.readers.imageBased.container.ImageScalingSelect.original'),
								value: 'NONE',
							},
						]}
						{...form.register('defaultReadingImageScaleFit')}
					/>
					<Text size="xs" variant="muted">
						{t(getKey('imageScaling.description'))}
					</Text>
				</div>

				<div className="gap-2 flex flex-col">
					<Label>{translate('shared.readerSettings.readingDirection.label')}</Label>
					<NativeSelect
						options={[
							{
								label: translate('shared.readerSettings.readingDirection.options.LTR'),
								value: 'LTR',
							},
							{
								label: translate('shared.readerSettings.readingDirection.options.RTL'),
								value: 'RTL',
							},
						]}
						{...form.register('defaultReadingDir')}
					/>
					<Text size="xs" variant="muted">
						{t(getKey('readingDirection.description'))}
					</Text>
				</div>
			</div>

			<div className="gap-2 md:w-2/3 flex flex-col">
				<Label>{t(getKey('readingMode.label'))}</Label>
				<NativeSelect
					options={[
						{
							label: t('components.readers.imageBased.container.ReadingModeSelect.verticalScroll'),
							value: 'CONTINUOUS_VERTICAL',
						},
						{
							label: t(
								'components.readers.imageBased.container.ReadingModeSelect.horizontalScroll',
							),
							value: 'CONTINUOUS_HORIZONTAL',
						},
						{
							label: t('components.readers.imageBased.container.ReadingModeSelect.paged'),
							value: 'PAGED',
						},
					]}
					{...form.register('defaultReadingMode')}
				/>
				<Text size="xs" variant="muted">
					{t(getKey('readingMode.description'))}
				</Text>
			</div>
		</>
	)
}

const LOCALE_KEY = 'createOrUpdateLibraryForm.fields.readingSettings'
const getKey = (key: string) => `${LOCALE_KEY}.${key}`
