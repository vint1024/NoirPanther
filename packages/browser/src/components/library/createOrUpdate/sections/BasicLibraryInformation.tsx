import { Button, InputGroup, NewCard, Text } from '@stump/components'
import { OrganizationMode, UserPermission } from '@stump/graphql'
import { Folder, Plus, X } from 'lucide-react'
import { Suspense } from 'react'
import { useFormContext, useFormState, useWatch } from 'react-hook-form'

import TagSelect from '@/components/TagSelect'
import { useAppContext } from '@/context'
import { useTranslate } from '@/hooks/useTranslate'
import { useLibraryContextSafe } from '@/scenes/library/context'

import { CreateOrUpdateLibrarySchema } from '../schema'
import LibraryTypeSelect from './LibraryType'

const LOCALE_KEY = 'createOrUpdateLibraryForm'
const getKey = (key: string) => `${LOCALE_KEY}.fields.${key}`

type Props = {
	/** Opens the directory picker for the main path or for one of the additional folders */
	onPickDirectory: (field: 'path' | `extraPaths.${number}`) => void
}

export default function BasicLibraryInformation({ onPickDirectory }: Props) {
	const form = useFormContext<CreateOrUpdateLibrarySchema>()
	const ctx = useLibraryContextSafe()
	const { checkPermission } = useAppContext()

	const isCreatingLibrary = !ctx?.library
	const isMetadata =
		useWatch({ control: form.control, name: 'organizationMode' }) === OrganizationMode.Metadata
	const tags = useWatch({ control: form.control, name: 'tags' })
	// NoirPanther (A1): a library can span several folders on disk
	const extraPaths = useWatch({ control: form.control, name: 'extraPaths' }) ?? []

	const { t } = useTranslate()
	const { errors } = useFormState({
		control: form.control,
	})

	return (
		<>
			<NewCard label={t(`${LOCALE_KEY}.sections.details`)}>
				<NewCard.InputRow
					label={t(getKey('name.label'))}
					description={t(getKey('name.description'))}
					placeholder={t(getKey('name.placeholder'))}
					required={isCreatingLibrary}
					errorMessage={errors.name?.message}
					data-1p-ignore
					{...form.register('name')}
				/>

				<NewCard.TextAreaRow
					label={t(getKey('description.label'))}
					description={t(getKey('description.description'))}
					placeholder={t(getKey('description.placeholder'))}
					{...form.register('description')}
				/>

				<Suspense fallback={null}>
					<NewCard.Row label={t(getKey('tags.label'))} description={t(getKey('tags.description'))}>
						<TagSelect selected={tags} onChange={(value) => form.setValue('tags', value)} />
					</NewCard.Row>
				</Suspense>

				<LibraryTypeSelect />
			</NewCard>

			<NewCard label={t(`${LOCALE_KEY}.sections.folders`)}>
				<NewCard.Row label={t(getKey('path.label'))} description={t(getKey('path.description'))}>
					<div className="gap-1.5 lg:flex-1 flex w-full flex-col">
						<InputGroup>
							<InputGroup.Input
								id="path"
								placeholder={t(getKey('path.placeholder'))}
								required={isCreatingLibrary}
								aria-invalid={!!errors.path?.message}
								{...form.register('path')}
							/>
							{checkPermission(UserPermission.FileExplorer) && (
								<InputGroup.Addon align="inline-end">
									<InputGroup.Button
										type="button"
										variant="ghost"
										size="icon-xs"
										onClick={() => onPickDirectory('path')}
									>
										<Folder className="h-4 w-4 text-muted-foreground" />
									</InputGroup.Button>
								</InputGroup.Addon>
							)}
						</InputGroup>
						{errors.path?.message && (
							<Text variant="danger" size="xs">
								{errors.path.message}
							</Text>
						)}
					</div>
				</NewCard.Row>

				<NewCard.Row
					label={t(getKey('extraPaths.label'))}
					description={t(getKey('extraPaths.description'))}
				>
					<div className="gap-1.5 lg:flex-1 flex w-full flex-col">
						{extraPaths.map((_, index) => (
							<div key={index} className="gap-2 flex w-full items-center">
								<InputGroup className="flex-1">
									<InputGroup.Input
										placeholder={t(getKey('path.placeholder'))}
										aria-invalid={!!errors.extraPaths?.[index]?.message}
										{...form.register(`extraPaths.${index}`)}
									/>
									{checkPermission(UserPermission.FileExplorer) && (
										<InputGroup.Addon align="inline-end">
											<InputGroup.Button
												type="button"
												variant="ghost"
												size="icon-xs"
												onClick={() => onPickDirectory(`extraPaths.${index}`)}
											>
												<Folder className="h-4 w-4 text-muted-foreground" />
											</InputGroup.Button>
										</InputGroup.Addon>
									)}
								</InputGroup>
								<Button
									type="button"
									variant="ghost"
									size="icon"
									title={t(getKey('extraPaths.removeFolder'))}
									aria-label={t(getKey('extraPaths.removeFolder'))}
									onClick={() =>
										form.setValue(
											'extraPaths',
											extraPaths.filter((_, i) => i !== index),
											{ shouldDirty: true },
										)
									}
								>
									<X className="h-4 w-4 text-muted-foreground" />
								</Button>
							</div>
						))}

						{errors.extraPaths?.message && (
							<Text variant="danger" size="xs">
								{errors.extraPaths.message}
							</Text>
						)}

						<div>
							<Button
								type="button"
								variant="outline"
								size="sm"
								onClick={() =>
									form.setValue('extraPaths', [...extraPaths, ''], { shouldDirty: true })
								}
							>
								<Plus className="mr-2 h-4 w-4" />
								{t(getKey('extraPaths.addFolder'))}
							</Button>
						</div>
					</div>
				</NewCard.Row>

				<NewCard.InputRow
					label={t(getKey('oneshotsDirectory.label'))}
					id="oneshotsDirectory"
					placeholder={t(getKey('oneshotsDirectory.placeholder'))}
					errorMessage={errors.oneshotsDirectory?.message}
					disabled={isMetadata}
					description={
						isMetadata
							? t(getKey('organization.mode.noOneshots'))
							: t(getKey('oneshotsDirectory.description'))
					}
					{...form.register('oneshotsDirectory')}
				/>
			</NewCard>
		</>
	)
}
